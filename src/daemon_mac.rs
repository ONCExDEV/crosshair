//! Background process on macOS: transparent click-through overlay, menu bar
//! icon, hotkeys. Event driven: it sleeps in the system's own event loop and
//! uses no CPU while idle.

use std::cell::{OnceCell, RefCell};
use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSApplicationDidChangeScreenParametersNotification, NSBackingStoreType, NSColor, NSControlStateValueOn,
    NSImage, NSMenu, NSMenuDelegate, NSMenuItem, NSPanel, NSScreen, NSScreenSaverWindowLevel, NSStatusBar, NSStatusItem, NSView, NSWindowCollectionBehavior, NSWindowStyleMask,
    NSWorkspace, NSWorkspaceDidActivateApplicationNotification,
};
use objc2_core_foundation::CFData;
use objc2_core_graphics::{CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSTimer};

use xh::config::Hotkey;
use xh::state::State;
use xh::{live, mac, render, sys};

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

struct App {
    mtm: MainThreadMarker,
    state: State,
    panel: Retained<NSPanel>,
    item: Retained<NSStatusItem>,
    menu: Retained<NSMenu>,
    delegate: Retained<Delegate>,
    keys: Vec<(*mut c_void, Action)>,
    /// Looks at the recorded buttons. Only there while there are any.
    timer: Option<Retained<NSTimer>>,
}

thread_local! {
    static APP: OnceCell<RefCell<App>> = const { OnceCell::new() };
}

/// Everything here runs on the main thread. A call that comes in while another
/// one is busy is skipped instead of crashing.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.get().and_then(|a| a.try_borrow_mut().ok().map(|mut a| f(&mut a))))
}

// ------------------------------------------------------------------- hotkeys

/// The system's own global shortcuts (Carbon). They need no permission and only
/// see the registered combinations, not what is typed.
mod carbon {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct HotKeyId {
        pub signature: u32,
        pub id: u32,
    }

    #[repr(C)]
    pub struct EventType {
        pub class: u32,
        pub kind: u32,
    }

    pub type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

    pub const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
    pub const PRESSED: u32 = 5;
    pub const DIRECT: u32 = u32::from_be_bytes(*b"----");
    pub const KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
    pub const SHIFT: u32 = 0x200;
    pub const OPTION: u32 = 0x800;
    pub const CONTROL: u32 = 0x1000;

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        pub fn GetApplicationEventTarget() -> *mut c_void;
        pub fn InstallEventHandler(target: *mut c_void, handler: Handler, n: usize, kinds: *const EventType, data: *mut c_void, out: *mut *mut c_void) -> i32;
        pub fn RegisterEventHotKey(key: u32, mods: u32, id: HotKeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
        pub fn UnregisterEventHotKey(key: *mut c_void) -> i32;
        pub fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, actual: *mut u32, size: usize, actual_size: *mut usize, out: *mut c_void) -> i32;
    }
}

/// Place of a key on an Apple keyboard.
fn key_code(name: &str) -> Option<u32> {
    const LETTERS: [u32; 26] = [
        0x00, 0x0B, 0x08, 0x02, 0x0E, 0x03, 0x05, 0x04, 0x22, 0x26, 0x28, 0x25, 0x2E, 0x2D, 0x1F, 0x23, 0x0C, 0x0F, 0x01, 0x11, 0x20, 0x09, 0x0D, 0x07, 0x10, 0x06,
    ];
    const DIGITS: [u32; 10] = [0x1D, 0x12, 0x13, 0x14, 0x15, 0x17, 0x16, 0x1A, 0x1C, 0x19];
    const F: [u32; 12] = [0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F];
    Some(match name {
        "Insert" => 0x72,
        "Delete" => 0x75,
        "Home" => 0x73,
        "End" => 0x77,
        "PageUp" => 0x74,
        "PageDown" => 0x79,
        "Left" => 0x7B,
        "Right" => 0x7C,
        "Down" => 0x7D,
        "Up" => 0x7E,
        "Escape" => 0x35,
        "Enter" => 0x24,
        n if n.len() == 1 => match n.as_bytes()[0].to_ascii_uppercase() {
            c @ b'A'..=b'Z' => LETTERS[(c - b'A') as usize],
            c @ b'0'..=b'9' => DIGITS[(c - b'0') as usize],
            _ => return None,
        },
        n => *F.get(n.strip_prefix('F')?.parse::<usize>().ok()?.checked_sub(1)?)?,
    })
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceKeyState(source: i32, key: u16) -> bool;
    fn CGEventSourceButtonState(source: i32, button: u32) -> bool;
    fn CGEventSourceFlagsState(source: i32) -> u64;
}

/// Every key that counts as this one (`config::button_names`).
fn key_codes(name: &str) -> Vec<u32> {
    const KEYPAD: [u32; 10] = [0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5B, 0x5C];
    match name {
        "Space" => vec![0x31],
        "Tab" => vec![0x30],
        "Enter" => vec![0x24, 0x4C],
        "Backspace" => vec![0x33],
        "," => vec![0x2B],
        "." => vec![0x2F],
        "/" => vec![0x2C],
        ";" => vec![0x29],
        "'" => vec![0x27],
        "[" => vec![0x21],
        "]" => vec![0x1E],
        "\\" => vec![0x2A],
        "`" => vec![0x32],
        "-" => vec![0x1B],
        "=" => vec![0x18],
        n => {
            let pad = n.parse::<usize>().ok().and_then(|d| KEYPAD.get(d)).copied();
            key_code(n).into_iter().chain(pad).collect()
        }
    }
}

/// Is this key or mouse button down right now? Asks the system about this one
/// button. No event is watched, so the game gets every press as usual.
fn button_down(name: &str) -> bool {
    // The state of everything in this login session.
    const SESSION: i32 = 0;
    let mouse = |b| unsafe { CGEventSourceButtonState(SESSION, b) };
    let flag = |f| unsafe { CGEventSourceFlagsState(SESSION) } & f != 0;
    match name {
        "Mouse1" => mouse(0),
        "Mouse2" => mouse(1),
        "Mouse3" => mouse(2),
        "Mouse4" => mouse(3),
        "Mouse5" => mouse(4),
        "Shift" => flag(0x2_0000),
        "Ctrl" => flag(0x4_0000),
        "Alt" => flag(0x8_0000),
        n => key_codes(n).into_iter().any(|k| unsafe { CGEventSourceKeyState(SESSION, k as u16) }),
    }
}

extern "C" fn on_hotkey(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    let mut id = carbon::HotKeyId::default();
    let size = std::mem::size_of_val(&id);
    let got = unsafe { carbon::GetEventParameter(event, carbon::DIRECT, carbon::KEY_ID, std::ptr::null_mut(), size, std::ptr::null_mut(), &mut id as *mut _ as *mut c_void) };
    if got == 0 {
        with_app(|a| {
            if let Some((_, action)) = a.keys.get(id.id as usize).copied() {
                a.act(action);
            }
        });
    }
    0
}

impl App {
    fn release_keys(&mut self) {
        for (key, _) in self.keys.drain(..) {
            if !key.is_null() {
                unsafe { carbon::UnregisterEventHotKey(key) };
            }
        }
    }

    fn take_keys(&mut self) {
        self.release_keys();
        let hk = &self.state.cfg.hotkeys;
        let mods = |h: &Hotkey| h.ctrl as u32 * carbon::CONTROL + h.alt as u32 * carbon::OPTION + h.shift as u32 * carbon::SHIFT;
        let main = [(&hk.toggle, Action::Toggle), (&hk.next, Action::Next), (&hk.drag, Action::Move), (&hk.settings, Action::Open)];
        let mut want: Vec<(Option<u32>, u32, Action)> = main.map(|(h, a)| (key_code(&h.key), mods(h), a)).into();
        if self.state.moving {
            want.push((key_code("Escape"), 0, Action::Cancel));
            want.push((key_code("Enter"), 0, Action::Done));
            for (key, x, y) in [("Left", -1, 0), ("Right", 1, 0), ("Up", 0, -1), ("Down", 0, 1)] {
                want.push((key_code(key), 0, Action::Nudge(x, y)));
                want.push((key_code(key), carbon::SHIFT, Action::Nudge(x * 10, y * 10)));
            }
        }
        for (code, mods, action) in want {
            let Some(code) = code else { continue };
            let mut key = std::ptr::null_mut();
            let id = carbon::HotKeyId { signature: u32::from_be_bytes(*b"Pin1"), id: self.keys.len() as u32 };
            // Stays null when another program has this key. Then it stays theirs.
            unsafe { carbon::RegisterEventHotKey(code, mods, id, carbon::GetApplicationEventTarget(), 0, &mut key) };
            self.keys.push((key, action));
        }
    }

    // --------------------------------------------------------------- drawing

    /// Cocoa counts from the bottom left of the main screen.
    fn main_height() -> f64 {
        sys::monitors()[0].h() as f64
    }

    /// The timer only runs while there is a button to look at.
    fn sync_timer(&mut self) {
        let want = self.state.wants_buttons();
        if !want {
            if let Some(t) = self.timer.take() {
                t.invalidate();
            }
        } else if self.timer.is_none() {
            let every = live::INTERVAL as f64 / 1000.0;
            self.timer = Some(unsafe { NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(every, &self.delegate, sel!(look:), None, true) });
        }
    }

    fn refresh(&mut self) {
        self.sync_timer();
        if !self.state.visible() {
            self.panel.orderOut(None);
            return;
        }
        let mons = sys::monitors();
        let (cx, cy) = self.state.center(&mons);
        let scale = self.scale_at(cx as f64, Self::main_height() - cy as f64);
        // One crosshair pixel is one point, drawn as sharp as the screen can.
        let mut look = self.state.profile().clone();
        look.opacity *= self.state.strength();
        let f = render::render_scaled(&look, self.state.moving, scale as f32);
        let (w, h) = (f.w as f64 / scale, f.h as f64 / scale);
        let Some(image) = picture(f.w, f.h, &f.rgba) else { return };
        let corner = NSPoint::new(cx as f64 - w / 2.0, Self::main_height() - cy as f64 - h / 2.0);
        self.panel.setFrame_display(NSRect::new(corner, NSSize::new(w, h)), true);
        if let Some(layer) = self.panel.contentView().and_then(|v| v.layer()) {
            let image: &AnyObject = image.as_ref();
            unsafe { layer.setContents(Some(image)) };
        }
        self.panel.setIgnoresMouseEvents(!self.state.moving);
        self.panel.orderFrontRegardless();
    }

    /// How many real pixels a point has on the screen at this place.
    fn scale_at(&self, x: f64, y: f64) -> f64 {
        let screens = NSScreen::screens(self.mtm);
        let on = screens.iter().find(|s| {
            let r = s.frame();
            x >= r.origin.x && x < r.origin.x + r.size.width && y >= r.origin.y && y < r.origin.y + r.size.height
        });
        on.map(|s| s.backingScaleFactor()).unwrap_or(1.0).clamp(1.0, 4.0)
    }

    // --------------------------------------------------------------- actions

    fn act(&mut self, a: Action) {
        match a {
            Action::Toggle => self.state.toggle(),
            Action::Next => self.state.next(),
            Action::Move => return self.set_moving(!self.state.moving, true),
            Action::Cancel => return self.set_moving(false, false),
            Action::Done => return self.set_moving(false, true),
            Action::Open => return sys::open_settings(),
            Action::Nudge(x, y) => {
                let at = self.panel.frame().origin;
                return self.panel.setFrameOrigin(NSPoint::new(at.x + x as f64, at.y - y as f64));
            }
        }
        self.refresh();
    }

    fn set_moving(&mut self, on: bool, save: bool) {
        if self.state.moving == on {
            return;
        }
        if !on && save {
            let r = self.panel.frame();
            let middle = (r.origin.x + r.size.width / 2.0, Self::main_height() - r.origin.y - r.size.height / 2.0);
            self.state.save_center((middle.0.round() as i32, middle.1.round() as i32), &sys::monitors());
        }
        self.state.moving = on;
        self.take_keys();
        self.refresh();
    }

    fn front_changed(&mut self) {
        let name = if self.state.needs_front() { mac::front_program() } else { None };
        self.state.front_changed(name);
    }

    fn message(&mut self, m: &str) {
        match m {
            sys::MSG_QUIT => NSApplication::sharedApplication(self.mtm).terminate(None),
            sys::MSG_RELOAD => {
                self.state.reload();
                self.take_keys();
                self.front_changed();
                if !self.state.moving {
                    self.refresh();
                }
            }
            sys::MSG_TOGGLE => self.act(Action::Toggle),
            sys::MSG_NEXT => self.act(Action::Next),
            sys::MSG_DRAG => self.act(Action::Move),
            sys::MSG_SETTINGS => self.act(Action::Open),
            sys::MSG_PAUSE_KEYS => {
                self.state.pause(true);
                self.release_keys();
                self.sync_timer();
            }
            sys::MSG_RESUME_KEYS => {
                self.state.pause(false);
                self.take_keys();
                self.refresh();
            }
            _ => {
                if let Some(i) = m.strip_prefix(sys::MSG_PICK).and_then(|i| i.parse().ok()) {
                    self.state.pick(i);
                    self.refresh();
                }
            }
        }
    }

    // ------------------------------------------------------------------ menu

    /// Filled right before it opens, so it is always up to date.
    fn fill_menu(&self) {
        self.menu.removeAllItems();
        let add = |title: &str, tag: isize, checked: bool| {
            let action = Some(sel!(menuPick:));
            let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(self.mtm), &NSString::from_str(title), action, &NSString::new()) };
            unsafe { item.setTarget(Some(&self.delegate)) };
            item.setTag(tag);
            if checked {
                item.setState(NSControlStateValueOn);
            }
            self.menu.addItem(&item);
        };
        let line = || self.menu.addItem(&NSMenuItem::separatorItem(self.mtm));
        add("Show crosshair", TAG_TOGGLE, self.state.cfg.enabled);
        line();
        for (i, p) in self.state.cfg.profiles.iter().enumerate() {
            add(&p.name, i as isize, i == self.state.displayed());
        }
        line();
        add("Move crosshair", TAG_MOVE, false);
        add("Open Pinpoint", TAG_OPEN, false);
        line();
        add("Quit Pinpoint", TAG_QUIT, false);
    }
}

const TAG_TOGGLE: isize = -1;
const TAG_MOVE: isize = -2;
const TAG_OPEN: isize = -3;
const TAG_QUIT: isize = -4;

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and there is no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PinpointDelegate"]
    struct Delegate;

    impl Delegate {
        #[unsafe(method(menuPick:))]
        fn menu_pick(&self, item: &NSMenuItem) {
            // Sent as a message, so it runs after the menu has closed.
            let msg = match item.tag() {
                TAG_TOGGLE => sys::MSG_TOGGLE.to_string(),
                TAG_MOVE => sys::MSG_DRAG.to_string(),
                TAG_OPEN => sys::MSG_SETTINGS.to_string(),
                TAG_QUIT => sys::MSG_QUIT.to_string(),
                i => format!("{}{i}", sys::MSG_PICK),
            };
            on_main(msg);
        }

        #[unsafe(method(frontChanged:))]
        fn front_changed(&self, _: &NSNotification) {
            with_app(|a| {
                if a.state.needs_front() || a.state.cfg.keep_on_top {
                    a.front_changed();
                    if !a.state.moving {
                        a.refresh();
                    }
                }
            });
        }

        #[unsafe(method(look:))]
        fn look(&self, _: &NSTimer) {
            with_app(|a| {
                if a.state.look_at_buttons(&button_down) {
                    a.refresh();
                }
            });
        }

        #[unsafe(method(screensChanged:))]
        fn screens_changed(&self, _: &NSNotification) {
            with_app(|a| {
                if !a.state.moving {
                    a.refresh();
                }
            });
        }
    }

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSMenuDelegate for Delegate {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, _: &NSMenu) {
            with_app(|a| a.fill_menu());
        }
    }

    unsafe impl NSApplicationDelegate for Delegate {
        /// Double-clicking the app while it already runs.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _: &NSApplication, _: bool) -> bool {
            on_main(sys::MSG_SETTINGS.to_string());
            false
        }
    }
);

// ------------------------------------------------------------------- helpers

extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(queue: *const c_void, data: *mut c_void, work: extern "C" fn(*mut c_void));
}

/// Handles a message on the main thread. Can be called from any thread.
fn on_main(msg: String) {
    extern "C" fn work(data: *mut c_void) {
        // SAFETY: made by `Box::into_raw` below, and used once.
        let msg = unsafe { Box::from_raw(data as *mut String) };
        with_app(|a| a.message(&msg));
    }
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, Box::into_raw(Box::new(msg)) as *mut c_void, work) };
}

/// A system picture from premultiplied RGBA pixels.
fn picture(w: u32, h: u32, rgba: &[u8]) -> Option<objc2_core_foundation::CFRetained<CGImage>> {
    let data = CFData::from_bytes(rgba);
    let source = CGDataProvider::with_cf_data(Some(&data))?;
    let colors = CGColorSpace::new_device_rgb()?;
    let order = CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0);
    let (w, h) = (w as usize, h as usize);
    unsafe { CGImage::new(w, h, 8, 32, w * 4, Some(&colors), order, Some(&source), std::ptr::null(), false, CGColorRenderingIntent::RenderingIntentDefault) }
}

fn make_panel(mtm: MainThreadMarker) -> Retained<NSPanel> {
    let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0, 1.0));
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm), rect, style, NSBackingStoreType::Buffered, false);
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(false);
    panel.setHidesOnDeactivate(false);
    panel.setIgnoresMouseEvents(true);
    panel.setMovableByWindowBackground(true);
    panel.setLevel(NSScreenSaverWindowLevel);
    // On every desktop, and next to a fullscreen game.
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle,
    );
    let view = NSView::initWithFrame(NSView::alloc(mtm), rect);
    view.setWantsLayer(true);
    panel.setContentView(Some(&view));
    panel
}

pub fn run() {
    let sys::Start::Run { background } = sys::start() else { return };
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    // No icon in the Dock; the menu bar is enough.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(mtm), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let menu = NSMenu::new(mtm);
    menu.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(-2.0);
    item.setMenu(Some(&menu));
    let logo = render::logo(36);
    if let (Some(button), Some(image)) = (item.button(mtm), picture(36, 36, logo.data())) {
        let image = NSImage::initWithCGImage_size(NSImage::alloc(), &image, NSSize::new(18.0, 18.0));
        button.setImage(Some(&image));
    }

    let kinds = [carbon::EventType { class: carbon::KEYBOARD, kind: carbon::PRESSED }];
    unsafe {
        carbon::InstallEventHandler(carbon::GetApplicationEventTarget(), on_hotkey, 1, kinds.as_ptr(), std::ptr::null_mut(), std::ptr::null_mut());
        NSWorkspace::sharedWorkspace().notificationCenter().addObserver_selector_name_object(&delegate, sel!(frontChanged:), Some(NSWorkspaceDidActivateApplicationNotification), None);
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&delegate, sel!(screensChanged:), Some(NSApplicationDidChangeScreenParametersNotification), None);
    }

    let all = App { mtm, state: State::load(), panel: make_panel(mtm), item, menu, delegate, keys: Vec::new(), timer: None };
    APP.with(|a| drop(a.set(RefCell::new(all))));
    sys::on_message(on_main);
    let open = with_app(|a| {
        a.take_keys();
        a.front_changed();
        a.refresh();
        a.state.cfg.open_settings_on_start
    });
    if !background && open == Some(true) {
        sys::open_settings();
    }
    app.run();
    // Keeps the menu bar icon alive until here.
    with_app(|a| NSStatusBar::systemStatusBar().removeStatusItem(&a.item));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_on_the_list_exists() {
        for k in xh::config::key_names() {
            assert!(key_code(&k).is_some(), "{k}");
        }
        assert_eq!((key_code("F1"), key_code("F12"), key_code("Z"), key_code("F13"), key_code("F0")), (Some(0x7A), Some(0x6F), Some(6), None, None));
        for k in xh::config::button_names() {
            assert!(k.starts_with("Mouse") || ["Shift", "Ctrl", "Alt"].contains(&k.as_str()) || !key_codes(&k).is_empty(), "{k}");
        }
    }
}
