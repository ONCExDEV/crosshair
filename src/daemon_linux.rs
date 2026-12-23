//! Background process on Linux: transparent click-through overlay, tray icon,
//! hotkeys. Event driven: it sleeps until the X server or another part of the
//! app has something to say, and uses no CPU while idle.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ksni::blocking::TrayMethods;
use rustix::event::{poll, PollFd, PollFlags};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xfixes::{self, ConnectionExt as _};
use x11rb::protocol::xinput::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use xh::config::Hotkey;
use xh::live;
use xh::render::{self, Frame};
use xh::state::State;
use xh::{linux, sys};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Toggle,
    Next,
    Move,
    Open,
    Cancel,
    Done,
    Nudge(i32, i32),
}

struct Overlay {
    c: RustConnection,
    root: Window,
    win: Window,
    gc: Gcontext,
    active_window: Atom,
    window_list: Atom,
    compositor: Atom,
    state: State,
    /// Top left corner and size of the window.
    at: (i32, i32),
    size: (u16, u16),
    /// Keys taken from the system: key code, modifiers, what it does.
    keys: Vec<(u8, u16, Action)>,
    /// Where the keys that can be recorded are on this keyboard.
    places: HashMap<String, Vec<u8>>,
    /// The mouse can be asked about its side buttons (XInput 2).
    side_buttons: bool,
    looked: Instant,
    /// The last key that was let go, to recognise a key that is held down.
    released: (u8, u32),
    /// Mouse and window place when a drag began.
    grip: Option<((i32, i32), (i32, i32))>,
    tray: Option<ksni::blocking::Handle<Tray>>,
}

const SHIFT: u16 = 1;
const CTRL: u16 = 4;
const ALT: u16 = 8;
/// Caps Lock and Num Lock do not matter for a shortcut.
const LOCKS: [u16; 4] = [0, 2, 16, 18];

fn keysym(name: &str) -> Option<u32> {
    Some(match name {
        "Insert" => 0xff63,
        "Delete" => 0xffff,
        "Home" => 0xff50,
        "End" => 0xff57,
        "PageUp" => 0xff55,
        "PageDown" => 0xff56,
        "Left" => 0xff51,
        "Up" => 0xff52,
        "Right" => 0xff53,
        "Down" => 0xff54,
        "Escape" => 0xff1b,
        "Enter" => 0xff0d,
        n if n.len() == 1 && n.as_bytes()[0].is_ascii_alphanumeric() => n.as_bytes()[0].to_ascii_lowercase() as u32,
        n => 0xffbd + n.strip_prefix('F')?.parse::<u32>().ok().filter(|i| (1..=12).contains(i))?,
    })
}

/// Every key that counts as this one (`config::button_names`).
fn keysyms(name: &str) -> Vec<u32> {
    match name {
        "Shift" => vec![0xffe1, 0xffe2],
        "Ctrl" => vec![0xffe3, 0xffe4],
        "Alt" => vec![0xffe9, 0xffea],
        "Space" => vec![0x20],
        "Tab" => vec![0xff09],
        "Enter" => vec![0xff0d, 0xff8d],
        "Backspace" => vec![0xff08],
        n => match n.as_bytes() {
            // A digit counts on the number pad too.
            [d @ b'0'..=b'9'] => vec![*d as u32, 0xffb0 + (*d - b'0') as u32],
            [c] if c.is_ascii_punctuation() => vec![*c as u32],
            _ => keysym(n).into_iter().collect(),
        },
    }
}

impl Overlay {
    fn new() -> Res<Self> {
        let (c, n) = x11rb::connect(None)?;
        let screen = &c.setup().roots[n];
        let root = screen.root;
        // A visual with transparency.
        let deep = screen.allowed_depths.iter().find(|d| d.depth == 32).and_then(|d| d.visuals.iter().find(|v| v.class == VisualClass::TRUE_COLOR));
        let visual = deep.ok_or("this X server has no transparent windows")?.visual_id;
        let (map, win, gc) = (c.generate_id()?, c.generate_id()?, c.generate_id()?);
        c.create_colormap(ColormapAlloc::NONE, map, root, visual)?;
        let look = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            // The window manager leaves this window alone: no frame, no
            // focus, no place in the task bar.
            .override_redirect(1)
            .colormap(map)
            .event_mask(EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::BUTTON_MOTION);
        c.create_window(32, win, root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, visual, &look)?.check()?;
        c.create_gc(gc, win, &CreateGCAux::new())?;
        c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, b"Pinpoint overlay")?;
        c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"pinpoint-overlay\0Pinpoint overlay\0")?;
        let kind = [linux::atom(&c, "_NET_WM_WINDOW_TYPE_NOTIFICATION")];
        c.change_property32(PropMode::REPLACE, win, linux::atom(&c, "_NET_WM_WINDOW_TYPE"), AtomEnum::ATOM, &kind)?;
        // No drop shadow around a crosshair.
        c.change_property32(PropMode::REPLACE, win, linux::atom(&c, "_COMPTON_SHADOW"), AtomEnum::CARDINAL, &[0])?;

        c.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE))?;
        c.xfixes_query_version(5, 0)?.reply()?;
        let compositor = linux::atom(&c, &format!("_NET_WM_CM_S{n}"));
        let news = xfixes::SelectionEventMask::SET_SELECTION_OWNER | xfixes::SelectionEventMask::SELECTION_WINDOW_DESTROY | xfixes::SelectionEventMask::SELECTION_CLIENT_CLOSE;
        c.xfixes_select_selection_input(win, compositor, news)?;
        if c.extension_information(randr::X11_EXTENSION_NAME)?.is_some() {
            c.randr_select_input(root, randr::NotifyMask::SCREEN_CHANGE)?;
        }
        let side_buttons = c.xinput_xi_query_version(2, 2).ok().and_then(|r| r.reply().ok()).is_some();
        let active_window = linux::atom(&c, "_NET_ACTIVE_WINDOW");
        let window_list = linux::atom(&c, "_NET_CLIENT_LIST");
        Ok(Self {
            root,
            win,
            gc,
            active_window,
            window_list,
            compositor,
            state: State::load(),
            at: (0, 0),
            size: (1, 1),
            keys: Vec::new(),
            places: HashMap::new(),
            side_buttons,
            looked: Instant::now(),
            released: (0, 0),
            grip: None,
            tray: None,
            c,
        })
    }

    // --------------------------------------------------------------- drawing

    fn refresh(&mut self) -> Res<()> {
        self.update_tray();
        if !self.state.visible() {
            self.c.unmap_window(self.win)?;
            return Ok(self.c.flush()?);
        }
        // Without a compositor there is no real transparency: the window is
        // cut out around the crosshair instead.
        let composited = self.c.get_selection_owner(self.compositor)?.reply()?.owner != x11rb::NONE;
        let strength = self.state.strength();
        let mut look = self.state.profile().clone();
        if composited {
            look.opacity *= strength;
        }
        let f = render::render(&look, self.state.moving);
        let (cx, cy) = self.state.center(&linux::monitors_of(&self.c, self.root));
        self.at = (cx - f.w as i32 / 2, cy - f.h as i32 / 2);
        self.size = (f.w as u16, f.h as u16);
        let cut = (!composited && !self.state.moving).then(|| solid_runs(&f, strength));
        self.show(&f, cut)
    }

    /// `cut`: the parts of the picture to show, or everything.
    fn show(&self, f: &Frame, cut: Option<Vec<Rectangle>>) -> Res<()> {
        let c = &self.c;
        let (w, h) = self.size;
        // The picture becomes the background of the window, so the X server
        // can repaint it without waking this process.
        let pixmap = c.generate_id()?;
        c.create_pixmap(32, pixmap, self.win, w, h)?;
        let row = w as usize * 4;
        const ROWS: usize = 32;
        for (k, part) in f.to_bgra().chunks(row * ROWS).enumerate() {
            c.put_image(ImageFormat::Z_PIXMAP, pixmap, self.gc, w, (part.len() / row) as u16, 0, (k * ROWS) as i16, 0, 32, part)?;
        }
        c.configure_window(self.win, &ConfigureWindowAux::new().x(self.at.0).y(self.at.1).width(w as u32).height(h as u32).stack_mode(StackMode::ABOVE))?;
        c.change_window_attributes(self.win, &ChangeWindowAttributesAux::new().background_pixmap(pixmap))?;
        c.free_pixmap(pixmap)?;

        match cut {
            None => c.shape_mask(shape::SO::SET, shape::SK::BOUNDING, self.win, 0, 0, x11rb::NONE)?,
            Some(runs) => c.shape_rectangles(shape::SO::SET, shape::SK::BOUNDING, ClipOrdering::UNSORTED, self.win, 0, 0, &runs)?,
        };
        // Every click goes to what is below, except while moving.
        if self.state.moving {
            c.shape_mask(shape::SO::SET, shape::SK::INPUT, self.win, 0, 0, x11rb::NONE)?;
        } else {
            c.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, self.win, 0, 0, &[])?;
        }
        c.clear_area(false, self.win, 0, 0, 0, 0)?;
        c.map_window(self.win)?;
        Ok(c.flush()?)
    }

    fn place(&mut self, x: i32, y: i32) -> Res<()> {
        self.at = (x, y);
        self.c.configure_window(self.win, &ConfigureWindowAux::new().x(x).y(y))?;
        Ok(self.c.flush()?)
    }

    // --------------------------------------------------------------- hotkeys

    fn release_keys(&mut self) -> Res<()> {
        self.c.ungrab_key(0u8, self.root, ModMask::ANY)?;
        self.keys.clear();
        Ok(self.c.flush()?)
    }

    fn take_keys(&mut self) -> Res<()> {
        self.release_keys()?;
        let hk = &self.state.cfg.hotkeys;
        let mods = |h: &Hotkey| h.ctrl as u16 * CTRL + h.alt as u16 * ALT + h.shift as u16 * SHIFT;
        let main = [(&hk.toggle, Action::Toggle), (&hk.next, Action::Next), (&hk.drag, Action::Move), (&hk.settings, Action::Open)];
        let mut want: Vec<(String, u16, Action)> = main.map(|(h, a)| (h.key.clone(), mods(h), a)).into();
        if self.state.moving {
            want.push(("Escape".into(), 0, Action::Cancel));
            want.push(("Enter".into(), 0, Action::Done));
            for (key, x, y) in [("Left", -1, 0), ("Right", 1, 0), ("Up", 0, -1), ("Down", 0, 1)] {
                want.push((key.into(), 0, Action::Nudge(x, y)));
                want.push((key.into(), SHIFT, Action::Nudge(x * 10, y * 10)));
            }
        }
        let s = self.c.setup();
        let (first, count) = (s.min_keycode, s.max_keycode - s.min_keycode + 1);
        let map = self.c.get_keyboard_mapping(first, count)?.reply()?;
        let per = (map.keysyms_per_keycode as usize).max(1);
        for (name, mods, action) in want {
            let Some(sym) = keysym(&name) else { continue };
            // The plain key first; digits need Shift on some keyboards.
            let at = (0..per).find_map(|col| map.keysyms.chunks(per).position(|k| k.get(col) == Some(&sym)));
            let Some(code) = at.map(|i| first + i as u8) else { continue };
            for lock in LOCKS {
                // Fails when another program has this key. Then it stays theirs.
                self.c.grab_key(true, self.root, ModMask::from(mods | lock), code, GrabMode::ASYNC, GrabMode::ASYNC)?.ignore_error();
            }
            self.keys.push((code, mods, action));
        }
        let place = |name: String| {
            let syms = keysyms(&name);
            let codes = map.keysyms.chunks(per).enumerate().filter(|(_, k)| k.iter().any(|s| syms.contains(s))).map(|(i, _)| first + i as u8).collect();
            (name, codes)
        };
        self.places = xh::config::button_names().into_iter().filter(|n| !n.starts_with("Mouse")).map(place).collect();
        Ok(self.c.flush()?)
    }

    /// Looks at the recorded buttons. This asks the X server which keys are
    /// down; nothing is grabbed, so the game gets every press as usual.
    fn look(&mut self) -> Res<()> {
        if !self.state.wants_buttons() || self.looked.elapsed() < Duration::from_millis(live::INTERVAL as u64) {
            return Ok(());
        }
        self.looked = Instant::now();
        let keys = self.c.query_keymap()?;
        // Bit n is mouse button n. Device 2 is always the main pointer.
        let mouse = if self.side_buttons {
            let r = self.c.xinput_xi_query_pointer(self.root, 2u16)?.reply()?;
            r.buttons.first().copied().unwrap_or(0)
        } else {
            (u16::from(self.c.query_pointer(self.root)?.reply()?.mask) as u32 >> 8 & 31) << 1
        };
        let keys = keys.reply()?.keys;
        let places = &self.places;
        let down = |name: &str| match name {
            "Mouse1" => mouse & 1 << 1 != 0,
            "Mouse2" => mouse & 1 << 3 != 0,
            "Mouse3" => mouse & 1 << 2 != 0,
            "Mouse4" => mouse & 1 << 8 != 0,
            "Mouse5" => mouse & 1 << 9 != 0,
            _ => places.get(name).is_some_and(|v| v.iter().any(|c| keys[*c as usize / 8] & 1 << (c % 8) != 0)),
        };
        if self.state.look_at_buttons(&down) {
            self.refresh()?;
        }
        Ok(())
    }

    // --------------------------------------------------------------- actions

    fn act(&mut self, a: Action) -> Res<()> {
        match a {
            Action::Toggle => self.state.toggle(),
            Action::Next => self.state.next(),
            Action::Move => return self.set_moving(!self.state.moving, true),
            Action::Cancel => return self.set_moving(false, false),
            Action::Done => return self.set_moving(false, true),
            Action::Nudge(x, y) => return self.place(self.at.0 + x, self.at.1 + y),
            Action::Open => {
                sys::open_settings();
                return Ok(());
            }
        }
        self.refresh()
    }

    fn set_moving(&mut self, on: bool, save: bool) -> Res<()> {
        if self.state.moving == on {
            return Ok(());
        }
        if !on && save {
            let middle = (self.at.0 + self.size.0 as i32 / 2, self.at.1 + self.size.1 as i32 / 2);
            self.state.save_center(middle, &linux::monitors_of(&self.c, self.root));
        }
        self.state.moving = on;
        self.grip = None;
        self.take_keys()?;
        self.refresh()
    }

    fn front_changed(&mut self) {
        let name = if self.state.needs_front() { linux::front_program(&self.c, self.root) } else { None };
        self.state.front_changed(name);
    }

    /// Returns false when it is time to stop.
    fn message(&mut self, m: &str) -> Res<bool> {
        match m {
            sys::MSG_QUIT => return Ok(false),
            sys::MSG_RELOAD => {
                self.state.reload();
                self.take_keys()?;
                self.front_changed();
                if !self.state.moving {
                    self.refresh()?;
                }
            }
            sys::MSG_TOGGLE => self.act(Action::Toggle)?,
            sys::MSG_NEXT => self.act(Action::Next)?,
            sys::MSG_DRAG => self.act(Action::Move)?,
            sys::MSG_SETTINGS => self.act(Action::Open)?,
            sys::MSG_PAUSE_KEYS => {
                self.state.pause(true);
                self.release_keys()?;
            }
            sys::MSG_RESUME_KEYS => {
                self.state.pause(false);
                self.take_keys()?;
                self.refresh()?;
            }
            _ => {
                if let Some(i) = m.strip_prefix(sys::MSG_PICK).and_then(|i| i.parse().ok()) {
                    self.state.pick(i);
                    self.refresh()?;
                }
            }
        }
        Ok(true)
    }

    fn event(&mut self, e: Event) -> Res<()> {
        match e {
            Event::KeyPress(k) => {
                let mods = u16::from(k.state) & (CTRL | ALT | SHIFT);
                let action = self.keys.iter().find(|(code, m, _)| *code == k.detail && *m == mods).map(|(_, _, a)| *a);
                // A held key arrives as a quick release and press. Only moving
                // with the arrows repeats.
                let held = self.released.0 == k.detail && k.time.wrapping_sub(self.released.1) <= 2;
                match action {
                    Some(a @ Action::Nudge(..)) => self.act(a)?,
                    Some(a) if !held => self.act(a)?,
                    _ => {}
                }
            }
            Event::KeyRelease(k) => self.released = (k.detail, k.time),
            Event::ButtonPress(b) if self.state.moving && b.detail == 1 => self.grip = Some(((b.root_x as i32, b.root_y as i32), self.at)),
            Event::ButtonRelease(_) => self.grip = None,
            Event::MotionNotify(m) => {
                if let Some((from, at)) = self.grip {
                    self.place(at.0 + m.root_x as i32 - from.0, at.1 + m.root_y as i32 - from.1)?;
                }
            }
            // Some desktops say nothing about the front window when the last one
            // closes, so the list of windows is watched too.
            Event::PropertyNotify(p) if p.window == self.root && (p.atom == self.active_window || p.atom == self.window_list) => {
                if self.state.cfg.keep_on_top || self.state.needs_front() {
                    self.front_changed();
                    // This also puts it back on top.
                    if !self.state.moving {
                        self.refresh()?;
                    }
                }
            }
            Event::RandrScreenChangeNotify(_) | Event::XfixesSelectionNotify(_) if !self.state.moving => self.refresh()?,
            Event::MappingNotify(m) if m.request != Mapping::POINTER => self.take_keys()?,
            _ => {}
        }
        Ok(())
    }

    fn update_tray(&self) {
        if let Some(t) = &self.tray {
            let now = Tray::of(&self.state);
            t.update(|t| *t = now);
        }
    }

    fn run(&mut self, rx: &mpsc::Receiver<String>, wake: &UnixStream) -> Res<()> {
        loop {
            while let Ok(m) = rx.try_recv() {
                if !self.message(&m)? {
                    return Ok(());
                }
            }
            self.look()?;
            self.c.flush()?;
            // Waiting for an answer can also read events into memory, so the
            // queue has to be empty right before going to sleep.
            let mut busy = false;
            while let Some(e) = self.c.poll_for_event()? {
                self.event(e)?;
                busy = true;
            }
            if busy {
                continue;
            }
            let mut fds = [PollFd::new(self.c.stream(), PollFlags::IN), PollFd::new(wake, PollFlags::IN)];
            // Sleeps until something happens, or until it is time to look at
            // the recorded buttons again.
            let nap = rustix::event::Timespec { tv_sec: 0, tv_nsec: live::INTERVAL as i64 * 1_000_000 };
            match poll(&mut fds, self.state.wants_buttons().then_some(&nap)) {
                Err(rustix::io::Errno::INTR) | Ok(_) => {}
                Err(e) => return Err(e.into()),
            }
            if !fds[1].revents().is_empty() {
                let _ = (&*wake).read(&mut [0u8; 64]);
            }
        }
    }
}

/// The solid parts of a picture, as one rectangle per run of pixels. With a
/// `strength` below 1 a fine pattern of pixels is left out, which looks
/// see-through.
fn solid_runs(f: &Frame, strength: f32) -> Vec<Rectangle> {
    const PATTERN: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let keep = (strength * 16.0).round() as u32;
    let solid = |x: u32, y: u32| f.rgba[((y * f.w + x) * 4 + 3) as usize] >= 128 && PATTERN[y as usize % 4][x as usize % 4] < keep;
    let mut out = Vec::new();
    for y in 0..f.h {
        let mut x = 0;
        while x < f.w {
            let from = x;
            while x < f.w && solid(x, y) {
                x += 1;
            }
            if x > from {
                out.push(Rectangle { x: from as i16, y: y as i16, width: (x - from) as u16, height: 1 });
            }
            x += 1;
        }
    }
    // More than one request to the X server can hold: leave the pattern out.
    if out.len() > 30_000 && keep > 0 && keep < 16 {
        return solid_runs(f, 1.0);
    }
    out
}

// ---------------------------------------------------------------------- tray

struct Tray {
    on: bool,
    shown: usize,
    names: Vec<String>,
}

impl Tray {
    fn of(s: &State) -> Self {
        Self { on: s.cfg.enabled, shown: s.displayed(), names: s.cfg.profiles.iter().map(|p| p.name.clone()).collect() }
    }
}

fn tell(msg: &str) {
    sys::notify(msg);
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "pinpoint".into()
    }

    fn title(&self) -> String {
        "Pinpoint".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let icon = |s: u32| {
            // ARGB, starting with the alpha.
            let data = render::tray_icon(s).chunks_exact(4).flat_map(|p| [p[3], p[2], p[1], p[0]]).collect();
            ksni::Icon { width: s as i32, height: s as i32, data }
        };
        vec![icon(24), icon(48)]
    }

    fn activate(&mut self, _: i32, _: i32) {
        tell(sys::MSG_SETTINGS);
    }

    fn secondary_activate(&mut self, _: i32, _: i32) {
        tell(sys::MSG_TOGGLE);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let item = |label: &str, msg: &'static str| StandardItem { label: label.into(), activate: Box::new(move |_: &mut Self| tell(msg)), ..Default::default() };
        // An underscore marks a shortcut letter in these menus.
        let options = self.names.iter().map(|n| RadioItem { label: n.replace('_', "__"), ..Default::default() }).collect();
        vec![
            CheckmarkItem { label: "Show crosshair".into(), checked: self.on, activate: Box::new(|_: &mut Self| tell(sys::MSG_TOGGLE)), ..Default::default() }.into(),
            MenuItem::Separator,
            RadioGroup { selected: self.shown, select: Box::new(|_: &mut Self, i| tell(&format!("{}{i}", sys::MSG_PICK))), options }.into(),
            MenuItem::Separator,
            item("Move crosshair", sys::MSG_DRAG).into(),
            item("Open Pinpoint", sys::MSG_SETTINGS).into(),
            MenuItem::Separator,
            item("Quit Pinpoint", sys::MSG_QUIT).into(),
        ]
    }
}

pub fn run() {
    let sys::Start::Run { background } = sys::start() else { return };
    let mut o = match Overlay::new() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("Pinpoint needs an X11 desktop, or Wayland with XWayland: {e}");
            std::process::exit(1);
        }
    };

    let (tx, rx) = mpsc::channel();
    let Ok((wake, bell)) = UnixStream::pair() else { return };
    sys::on_message(move |m| {
        let _ = tx.send(m);
        let _ = (&bell).write_all(&[1]);
    });

    o.front_changed();
    if let Err(e) = o.take_keys().and_then(|_| o.refresh()) {
        eprintln!("Pinpoint could not show the crosshair: {e}");
    }
    // The tray is extra: some desktops do not have one.
    o.tray = Tray::of(&o.state).assume_sni_available(true).spawn().ok();

    if !background && o.state.cfg.open_settings_on_start {
        sys::open_settings();
    }
    // An error here means the X server is gone, for example after logging out.
    if let Err(e) = o.run(&rx, &wake) {
        eprintln!("Pinpoint stopped: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_on_the_list_exists() {
        for k in xh::config::key_names() {
            assert!(keysym(&k).is_some(), "{k}");
        }
        assert_eq!((keysym("F1"), keysym("F12"), keysym("A"), keysym("F13")), (Some(0xffbe), Some(0xffc9), Some(0x61), None));
        for k in xh::config::button_names() {
            assert!(k.starts_with("Mouse") || !keysyms(&k).is_empty(), "{k}");
        }
    }

    #[test]
    fn the_cut_out_follows_the_crosshair() {
        let f = render::render(&xh::config::default_profiles()[0], false);
        let count = |strength| solid_runs(&f, strength).iter().map(|r| r.width as u32).sum::<u32>();
        let area = count(1.0);
        assert!(count(0.0) == 0 && count(0.5) > area / 4 && count(0.5) < area * 3 / 4);
        assert_eq!(area as usize, f.rgba.chunks(4).filter(|p| p[3] >= 128).count());
        assert!(area > 0);
    }
}
