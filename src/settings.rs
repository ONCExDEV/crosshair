//! The Pinpoint window. It runs as its own process only while it is open, so
//! its memory is released when it closes. Every change is saved to the config
//! file right away and the overlay is told to reload it.
//!
//! Layout: a sidebar with the on/off switch, the explorer, the editor and
//! "My crosshairs", and a main area with a live preview and four tabs (Shape,
//! Color, Position, Games). Everything else lives under Settings.

mod drawing;
mod editor;
mod explorer;
mod loadouts;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, FontFamily, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, TextStyle, Ui};
use xh::config::{self, Config, Hotkey, Hotkeys, Loadout, Profile};
use xh::shortcut::{self, Place, PLACES};
use xh::{render, sys, update, APP_NAME};

// ---------------------------------------------------------------------- theme

const ACCENT: Color32 = Color32::from_rgb(render::BRAND_ACCENT[0], render::BRAND_ACCENT[1], render::BRAND_ACCENT[2]);
const ACCENT_SOFT: Color32 = Color32::from_rgb(20, 52, 42);
const ON_ACCENT: Color32 = Color32::from_rgb(6, 26, 18);
const BG: Color32 = Color32::from_rgb(15, 16, 20);
const SIDE: Color32 = Color32::from_rgb(19, 20, 25);
const CARD: Color32 = Color32::from_rgb(24, 25, 31);
const CARD_HI: Color32 = Color32::from_rgb(31, 33, 41);
const INPUT: Color32 = Color32::from_rgb(12, 13, 17);
const BORDER: Color32 = Color32::from_rgb(38, 40, 50);
const TEXT: Color32 = Color32::from_rgb(236, 238, 243);
const SOFT_TEXT: Color32 = Color32::from_rgb(196, 200, 212);
const MUTED: Color32 = Color32::from_rgb(136, 141, 158);
const WARN: Color32 = Color32::from_rgb(255, 196, 92);
const DANGER: Color32 = Color32::from_rgb(255, 128, 128);

/// Colors offered as one-click swatches.
const SWATCHES: [(&str, [u8; 3]); 9] = [
    ("White", [255, 255, 255]),
    ("Green", [0, 255, 102]),
    ("Mint", [52, 228, 160]),
    ("Cyan", [0, 229, 255]),
    ("Yellow", [255, 214, 0]),
    ("Orange", [255, 140, 0]),
    ("Red", [255, 64, 64]),
    ("Pink", [255, 0, 200]),
    ("Purple", [150, 100, 255]),
];

/// The two halves of the "half light, half dark" preview background.
const SPLIT_LIGHT: Color32 = Color32::from_rgb(214, 218, 224);
const SPLIT_DARK: Color32 = Color32::from_rgb(22, 24, 28);

fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn bold(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

// ---------------------------------------------------------------------- state

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Crosshair,
    Explorer,
    Editor,
    Loadouts,
    Settings,
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Shape,
    Color,
    Position,
    Games,
}

#[derive(PartialEq, Clone, Copy)]
enum Modal {
    None,
    Gallery,
    Welcome,
    /// "Add shortcuts?" on its own, for people who already saw the welcome.
    Shortcuts,
    /// "What's new", once after an update and once for new users.
    News,
}

enum Upd {
    Idle,
    Checking,
    Latest,
    Installing,
    Available(update::Release),
    Failed(String),
}

#[derive(Clone, Copy)]
enum Act {
    Use,
    Rename,
    Duplicate,
    Copy,
    Up,
    Down,
    Delete,
}

#[derive(Clone, Copy)]
enum History {
    Undo,
    Redo,
}

/// What undo/redo restores: the crosshair list, which one is in use, and the
/// loadouts.
type Snapshot = (Vec<Profile>, usize, Vec<Loadout>);

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Cross,
    Dot,
    Circle,
    Square,
    Corners,
    Chevron,
    Image,
}

const PARTS: [Part; 7] = [Part::Cross, Part::Dot, Part::Circle, Part::Square, Part::Corners, Part::Chevron, Part::Image];

impl Part {
    fn label(self) -> &'static str {
        match self {
            Part::Cross => "Lines",
            Part::Dot => "Dot",
            Part::Circle => "Circle",
            Part::Square => "Square",
            Part::Corners => "Corners",
            Part::Chevron => "Arrow",
            Part::Image => "Image",
        }
    }

    fn flag(self, p: &mut Profile) -> &mut bool {
        match self {
            Part::Cross => &mut p.cross,
            Part::Dot => &mut p.dot,
            Part::Circle => &mut p.circle,
            Part::Square => &mut p.square,
            Part::Corners => &mut p.brackets,
            Part::Chevron => &mut p.chevron,
            Part::Image => &mut p.use_image,
        }
    }
}

struct App {
    cfg: Config,
    sel: usize,
    page: Page,
    tab: Tab,
    modal: Modal,
    dirty_since: Option<Instant>,
    last_mtime: Option<SystemTime>,
    last_poll: Instant,
    daemon_running: bool,
    autostart: bool,

    logo: egui::TextureHandle,
    preview: Option<egui::TextureHandle>,
    preview_key: String,
    thumbs: HashMap<String, egui::TextureHandle>,
    zoom: u32,

    running: Vec<String>,
    new_game: String,
    code_text: String,
    code_error: String,
    mons: Vec<sys::MonitorInfo>,
    /// Title of the shortcut row that is waiting for a key press.
    listening: Option<String>,
    /// The dialog that waits for a key or mouse button.
    rec: Option<loadouts::Recorder>,
    /// The loadout that is open.
    lo: usize,
    /// Show that loadout instead of the list.
    lo_open: bool,
    /// Where the editor goes back to.
    ed_back: Page,
    /// Show the preview see-through, as it is while the button is held.
    peek: bool,
    /// Ask about shortcuts after "What's new".
    ask_shortcuts: bool,
    focus_name: bool,
    toast: Option<(String, Instant)>,

    upd: Upd,
    upd_hidden: bool,
    upd_rx: Option<mpsc::Receiver<Result<Option<update::Release>, String>>>,
    install_rx: Option<(update::Release, mpsc::Receiver<Result<std::path::PathBuf, String>>)>,
    upd_error: Option<String>,

    ed: editor::Editor,
    /// Parts picked in the Shape and Color tabs, and of which crosshair.
    picked: Vec<usize>,
    picked_in: usize,
    ex: explorer::Explorer,

    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_edit: Option<Instant>,
    /// Counts mouse presses, and which one the last edit belongs to.
    press: u64,
    edit_press: u64,
    pressing: bool,
    pending_history: Option<History>,

    /// Shortcuts found on the desktop and in the Start menu, by `PLACES` index.
    shortcuts: [shortcut::Found; 2],
    /// The answers in the "add shortcuts?" question.
    want_shortcut: [bool; 2],
}

fn c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn from32(c: Color32) -> [u8; 4] {
    c.to_srgba_unmultiplied()
}

fn own_exe() -> std::path::PathBuf {
    std::env::current_exe().unwrap_or_else(|_| "Pinpoint.exe".into())
}

fn arg(name: &str) -> Option<String> {
    let mut it = std::env::args();
    while let Some(a) = it.next() {
        if a == name {
            return it.next();
        }
    }
    None
}

fn texture_options() -> egui::TextureOptions {
    // Thumbnails are drawn bigger than shown, so they are only ever shrunk.
    egui::TextureOptions::LINEAR
}

fn frame_image(f: &render::Frame) -> egui::ColorImage {
    egui::ColorImage::from_rgba_premultiplied([f.w as usize, f.h as usize], &f.rgba)
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        let logo = render::logo(128);
        let img = egui::ColorImage::from_rgba_premultiplied([logo.width() as usize, logo.height() as usize], logo.data());
        let cfg = Config::load();
        let sel = cfg.active;
        let welcome = !cfg.welcome_done;
        let mut app = Self {
            cfg,
            sel,
            page: Page::Crosshair,
            tab: Tab::Shape,
            modal: if welcome { Modal::Welcome } else { Modal::None },
            dirty_since: None,
            last_mtime: Config::mtime(),
            last_poll: Instant::now(),
            daemon_running: sys::overlay_running(),
            autostart: sys::autostart_enabled(),
            logo: ctx.load_texture("logo", img, egui::TextureOptions::LINEAR),
            preview: None,
            preview_key: String::new(),
            thumbs: HashMap::new(),
            zoom: 2,
            running: sys::running_apps(),
            new_game: String::new(),
            code_text: String::new(),
            code_error: String::new(),
            mons: sys::monitors(),
            listening: None,
            rec: None,
            lo: 0,
            lo_open: false,
            ed_back: Page::Crosshair,
            peek: false,
            ask_shortcuts: false,
            focus_name: false,
            toast: None,
            upd: Upd::Idle,
            upd_hidden: false,
            upd_rx: None,
            install_rx: None,
            upd_error: None,
            ed: Default::default(),
            picked: Vec::new(),
            picked_in: 0,
            ex: Default::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: None,
            press: 0,
            edit_press: 0,
            pressing: false,
            pending_history: None,
            shortcuts: Default::default(),
            want_shortcut: [true, true],
        };
        app.refresh_shortcuts();
        app.want_shortcut = [0, 1].map(|i| sys::SHORTCUTS && !app.shortcuts[i].has_current());
        if !welcome && !app.cfg.shortcuts_asked && app.want_shortcut.iter().any(|w| *w) {
            app.modal = Modal::Shortcuts;
        }
        if !welcome && app.cfg.news_seen < config::NEWS {
            app.ask_shortcuts = app.modal == Modal::Shortcuts;
            app.modal = Modal::News;
        }
        if app.cfg.check_updates {
            app.spawn_check(ctx);
        }
        // Optional flags, handy for screenshots:
        // --page settings|explorer|editor --tab color --sel 2 --bg 2 --modal gallery
        app.page = match arg("--page").as_deref() {
            Some("settings") => Page::Settings,
            Some("explorer") => Page::Explorer,
            Some("editor") => Page::Editor,
            Some("loadouts") => Page::Loadouts,
            _ => Page::Crosshair,
        };
        if let Some(t) = arg("--tool").and_then(|t| editor::tool_named(&t)) {
            app.ed.tool = t;
        }
        app.ed.show_first = arg("--layer").and_then(|n| n.parse().ok());
        app.tab = match arg("--tab").as_deref() {
            Some("color") => Tab::Color,
            Some("position") => Tab::Position,
            Some("games") => Tab::Games,
            _ => Tab::Shape,
        };
        if let Some(n) = arg("--loadout").and_then(|n| n.parse().ok()) {
            (app.lo, app.lo_open) = (n, true);
        }
        if let Some(n) = arg("--part").and_then(|n| n.parse().ok()) {
            app.picked = vec![n];
        }
        match arg("--modal").as_deref() {
            Some("gallery") => app.modal = Modal::Gallery,
            Some("welcome") => app.modal = Modal::Welcome,
            Some("shortcuts") => app.modal = Modal::Shortcuts,
            Some("news") => app.modal = Modal::News,
            Some("none") => app.modal = Modal::None,
            _ => {}
        }
        if let Some(n) = arg("--sel").and_then(|s| s.parse::<usize>().ok()) {
            app.sel = n.min(app.cfg.profiles.len() - 1);
            app.picked_in = app.sel;
        }
        if let Some(z) = arg("--zoom").and_then(|s| s.parse::<u32>().ok()) {
            app.zoom = z.clamp(1, 4);
        }
        if let Some(n) = arg("--bg").and_then(|s| s.parse::<usize>().ok()) {
            if n < app.cfg.preview_colors.len() {
                app.cfg.preview_color = n;
                app.cfg.preview_split = false;
            } else {
                app.cfg.preview_split = true;
            }
        }
        app
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    // ---------------------------------------------------------- shortcuts

    fn refresh_shortcuts(&mut self) {
        let exe = own_exe();
        self.shortcuts = PLACES.map(|p| shortcut::scan(p, &exe));
    }

    /// Creates or updates the shortcuts the user switched on in the question.
    fn apply_shortcut_choices(&mut self, changed: &mut bool) {
        let exe = own_exe();
        let mut made = Vec::new();
        let mut errors = Vec::new();
        for (i, place) in PLACES.iter().enumerate() {
            if self.want_shortcut[i] && !self.shortcuts[i].has_current() {
                match shortcut::add(*place, &exe) {
                    Ok(()) => made.push(place_name(*place)),
                    Err(e) => errors.push(e),
                }
            }
        }
        self.cfg.shortcuts_asked = true;
        *changed = true;
        self.refresh_shortcuts();
        if let Some(e) = errors.first() {
            self.toast(e.clone());
        } else if !made.is_empty() {
            self.toast(format!("Shortcut added: {}", made.join(" and ")));
        }
    }

    /// The two "shortcut?" switches, used by the welcome screen and the
    /// stand-alone question.
    fn shortcut_choices(&mut self, ui: &mut Ui) {
        egui::Frame::none().fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).rounding(12.0).inner_margin(egui::Margin::symmetric(16.0, 4.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.data_mut(|d| d.insert_temp(egui::Id::new("row_first"), true));
            let [there, old, new] = ["In the", "Update my", "Shortcut in the"].map(|t| format!("{t} {}", sys::APP_MENU));
            let old = old + " shortcut";
            for (i, place) in PLACES.iter().enumerate() {
                let found = &self.shortcuts[i];
                let (title, sub) = match (place, found.has_current(), !found.other_copy.is_empty()) {
                    (Place::Desktop, true, _) => ("On your desktop", "Already there"),
                    (Place::StartMenu, true, _) => (there.as_str(), "Already there"),
                    (Place::Desktop, false, true) => ("Update my desktop shortcut", "It still opens an older copy"),
                    (Place::StartMenu, false, true) => (old.as_str(), "It still opens an older copy"),
                    (Place::Desktop, false, false) => ("Shortcut on my desktop", "Double-click it to open Pinpoint"),
                    (Place::StartMenu, false, false) => (new.as_str(), sys::APP_MENU_HINT),
                };
                let done = found.has_current();
                row(ui, title, sub, |ui| {
                    if done {
                        ui.label(RichText::new("✔").color(ACCENT));
                    } else {
                        toggle(ui, &mut self.want_shortcut[i]);
                    }
                });
            }
        });
    }

    fn shortcuts_modal(&mut self, ctx: &egui::Context, changed: &mut bool) {
        let mut apply = false;
        let mut skip = false;
        let logo = self.logo.id();
        skip |= modal(ctx, "shortcuts", 470.0, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new((logo, vec2(40.0, 40.0))));
                ui.vertical(|ui| {
                    ui.label(RichText::new("Quick access").font(bold(20.0)).color(TEXT));
                    ui.label(RichText::new(format!("Want an easy way to open {APP_NAME}?")).color(MUTED));
                });
            });
            ui.add_space(12.0);
            self.shortcut_choices(ui);
            ui.add_space(6.0);
            ui.label(RichText::new("You can change this later in Settings.").size(12.5).color(MUTED));
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "Done") {
                    apply = true;
                }
                if ui.button("Not now").clicked() {
                    skip = true;
                }
            });
        });
        if apply {
            self.apply_shortcut_choices(changed);
            self.modal = Modal::None;
        } else if skip {
            self.cfg.shortcuts_asked = true;
            *changed = true;
            self.modal = Modal::None;
        }
    }

    // ------------------------------------------------------------- updates

    fn spawn_check(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        self.upd_rx = Some(rx);
        self.upd = Upd::Checking;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(update::check());
            ctx.request_repaint();
        });
    }

    fn poll_update(&mut self) {
        let Some(rx) = &self.upd_rx else { return };
        if let Ok(r) = rx.try_recv() {
            self.upd = match r {
                Ok(Some(v)) => Upd::Available(v),
                Ok(None) => Upd::Latest,
                Err(e) => Upd::Failed(e),
            };
            self.upd_rx = None;
        }
    }

    /// Downloads and installs the new version, then restarts with it.
    fn start_update(&mut self, ctx: &egui::Context) {
        let Upd::Available(release) = &self.upd else { return };
        let Some(file) = release.file.clone() else {
            sys::open_url(update::RELEASES_PAGE);
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.install_rx = Some((release.clone(), rx));
        self.upd = Upd::Installing;
        self.upd_error = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(update::install(&file));
            ctx.request_repaint();
        });
    }

    fn poll_install(&mut self, ctx: &egui::Context) {
        let Some((release, rx)) = &self.install_rx else { return };
        let Ok(result) = rx.try_recv() else { return };
        match result {
            Ok(exe) => {
                // Save first: the new version reads the same settings.
                if self.dirty_since.is_some() {
                    self.commit();
                }
                update::restart(&exe);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => {
                self.upd = Upd::Available(release.clone());
                self.upd_error = Some(e);
                self.upd_hidden = false;
            }
        }
        self.install_rx = None;
    }

    // --------------------------------------------------------- saving, sync

    fn poll_external(&mut self) {
        if self.last_poll.elapsed() < Duration::from_millis(700) {
            return;
        }
        self.last_poll = Instant::now();
        self.daemon_running = sys::overlay_running();
        if self.dirty_since.is_none() {
            let m = Config::mtime();
            if m != self.last_mtime {
                self.last_mtime = m;
                self.cfg = Config::load();
                self.sel = self.sel.min(self.cfg.profiles.len() - 1);
            }
        }
    }

    /// Write the config to disk and tell the overlay to reload it.
    fn commit(&mut self) {
        self.cfg.sanitize();
        if self.cfg.save().is_ok() {
            self.last_mtime = Config::mtime();
        }
        sys::notify(sys::MSG_RELOAD);
        self.dirty_since = None;
    }

    fn flush(&mut self, changed: bool, ctx: &egui::Context) {
        if changed {
            self.dirty_since = Some(Instant::now());
        }
        if let Some(t) = self.dirty_since {
            if t.elapsed() >= Duration::from_millis(100) {
                self.commit();
            } else {
                ctx.request_repaint_after(Duration::from_millis(110));
            }
        }
    }

    // ---------------------------------------------------------- undo/redo

    fn snapshot(&self) -> Snapshot {
        (self.cfg.profiles.clone(), self.cfg.active, self.cfg.loadouts.clone())
    }

    /// Everything that happens during one mouse press is one step. So are
    /// edits without the mouse that follow each other quickly (typing).
    fn record(&mut self, before: Snapshot) {
        if before == self.snapshot() {
            return;
        }
        let paused = self.last_edit.map(|t| t.elapsed() > Duration::from_millis(700)).unwrap_or(true);
        let new_step = self.press != self.edit_press || (paused && !self.pressing) || self.last_edit.is_none();
        self.edit_press = self.press;
        if new_step {
            self.undo.push(before);
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.last_edit = Some(Instant::now());
    }

    fn apply_history(&mut self, h: History) -> bool {
        let (from, to) = match h {
            History::Undo => (&mut self.undo, &mut self.redo),
            History::Redo => (&mut self.redo, &mut self.undo),
        };
        let Some(s) = from.pop() else { return false };
        to.push((self.cfg.profiles.clone(), self.cfg.active, self.cfg.loadouts.clone()));
        self.cfg.profiles = s.0;
        self.cfg.active = s.1;
        self.cfg.loadouts = s.2;
        self.cfg.sanitize();
        self.sel = self.sel.min(self.cfg.profiles.len() - 1);
        self.last_edit = None;
        true
    }

    // ---------------------------------------------------------- textures

    /// The preview is drawn at zoom x screen scale in real screen pixels, so
    /// it is shown 1:1: smooth when zoomed in, pixel-exact at 1x.
    fn update_preview(&mut self, ctx: &egui::Context) {
        let p = &self.cfg.profiles[self.sel];
        let scale = self.zoom as f32 * ctx.pixels_per_point();
        let key = format!("{p:?}@{scale}");
        if key == self.preview_key && self.preview.is_some() {
            return;
        }
        let img = frame_image(&render::render_scaled(p, false, scale));
        let opts = egui::TextureOptions::NEAREST;
        match &mut self.preview {
            Some(t) => t.set(img, opts),
            None => self.preview = Some(ctx.load_texture("preview", img, opts)),
        }
        self.preview_key = key;
    }

    /// A small picture of a crosshair. Returns the texture and its size in
    /// points at 1x. It is drawn at twice the screen scale so it stays
    /// smooth when shown at 2x.
    fn thumb(&mut self, ctx: &egui::Context, p: &Profile) -> (egui::TextureId, egui::Vec2) {
        let mut q = p.clone();
        q.id = 0;
        q.name.clear();
        q.games.clear();
        let scale = 2.0 * ctx.pixels_per_point();
        let key = format!("{q:?}@{scale}");
        if self.thumbs.len() > 300 {
            self.thumbs.clear();
        }
        let t = self.thumbs.entry(key).or_insert_with(|| ctx.load_texture("thumb", frame_image(&render::render_scaled(&q, false, scale)), texture_options()));
        (t.id(), t.size_vec2() / scale)
    }

    // ---------------------------------------------------------- actions

    fn add_profile(&mut self, p: Profile, changed: &mut bool) {
        self.cfg.profiles.push(Profile { id: 0, ..p });
        self.cfg.give_ids();
        self.sel = self.cfg.profiles.len() - 1;
        self.cfg.active = self.sel;
        self.page = Page::Crosshair;
        self.tab = Tab::Shape;
        *changed = true;
    }

    fn select(&mut self, i: usize, changed: &mut bool) {
        self.sel = i;
        self.page = Page::Crosshair;
        if self.cfg.active != i {
            self.cfg.active = i;
            *changed = true;
        }
    }

    fn apply_action(&mut self, i: usize, act: Act, ctx: &egui::Context, changed: &mut bool) {
        let n = self.cfg.profiles.len();
        match act {
            Act::Use => self.select(i, changed),
            Act::Rename => {
                self.sel = i;
                self.page = Page::Crosshair;
                self.focus_name = true;
            }
            Act::Duplicate => {
                let mut p = self.cfg.profiles[i].clone();
                p.name = format!("{} copy", p.name);
                p.games.clear();
                p.id = 0;
                self.cfg.profiles.insert(i + 1, p);
                self.cfg.give_ids();
                self.cfg.active = i + 1;
                self.sel = i + 1;
                self.page = Page::Crosshair;
                *changed = true;
            }
            Act::Copy => {
                ctx.copy_text(config::export_code(&self.cfg.profiles[i]));
                self.toast("Share code copied. Your friend pastes it under + Add.");
            }
            Act::Up | Act::Down => {
                let j = if matches!(act, Act::Up) { i.checked_sub(1) } else { (i + 1 < n).then_some(i + 1) };
                if let Some(j) = j {
                    self.cfg.profiles.swap(i, j);
                    let fix = |x: usize| if x == i { j } else if x == j { i } else { x };
                    self.cfg.active = fix(self.cfg.active);
                    self.sel = fix(self.sel);
                    *changed = true;
                }
            }
            Act::Delete => {
                if n > 1 {
                    let name = self.cfg.profiles.remove(i).name;
                    let last = self.cfg.profiles.len() - 1;
                    let fix = |x: usize| if x > i { x - 1 } else { x.min(last) };
                    self.cfg.active = fix(self.cfg.active);
                    self.sel = fix(self.sel);
                    *changed = true;
                    self.toast(format!("Deleted \"{name}\". Changed your mind? Press Undo."));
                }
            }
        }
    }

    fn import_code(&mut self, changed: &mut bool) {
        if self.import_loadout(changed) {
            return;
        }
        match config::import_any(&self.code_text) {
            Some(p) => {
                let name = p.name.clone();
                self.add_profile(p, changed);
                self.code_text.clear();
                self.code_error.clear();
                self.modal = Modal::None;
                self.toast(format!("Added \"{name}\""));
            }
            None => self.code_error = "That code doesn't work. Paste a Pinpoint code (XH1:... or XL1:...) or a Valorant code (0;P;...).".into(),
        }
    }

    // ---------------------------------------------------------- sidebar

    fn sidebar(&mut self, ui: &mut Ui, changed: &mut bool) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&self.logo).fit_to_exact_size(vec2(30.0, 30.0)));
            ui.add_space(2.0);
            ui.label(RichText::new(APP_NAME).font(bold(19.0)).color(TEXT));
        });
        ui.add_space(14.0);

        // The one switch everybody needs.
        let on = self.cfg.enabled;
        egui::Frame::none()
            .fill(if on { ACCENT_SOFT } else { CARD })
            .stroke(Stroke::new(1.0_f32, if on { Color32::from_rgb(40, 110, 86) } else { BORDER }))
            .rounding(12.0)
            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(if on { "Crosshair on" } else { "Crosshair off" }).font(bold(14.5)).color(TEXT));
                        ui.label(RichText::new(hotkey_text(&self.cfg.hotkeys.toggle)).size(11.5).color(MUTED));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle(ui, &mut self.cfg.enabled) {
                            *changed = true;
                        }
                    });
                });
            });
        ui.add_space(16.0);

        if nav_row(ui, "Explorer", Nav::Explorer, self.page == Page::Explorer).on_hover_text("10,000 ready-made crosshairs").clicked() {
            self.page = Page::Explorer;
        }
        if nav_row(ui, "Editor", Nav::Editor, false).on_hover_text("Draw and change every detail of this crosshair").clicked() {
            self.open_editor();
        }
        if nav_row(ui, "Loadouts", Nav::Loadouts, self.page == Page::Loadouts).on_hover_text("A crosshair per key, in a set per game").clicked() {
            self.page = Page::Loadouts;
            self.lo_open = false;
        }
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("MY CROSSHAIRS").size(11.0).font(bold(11.0)).color(MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let b = egui::Button::new(RichText::new("+  Add").size(13.0).color(ON_ACCENT).strong()).fill(ACCENT).stroke(Stroke::NONE).rounding(8.0).min_size(vec2(0.0, 26.0));
                if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Add a basic crosshair or paste a code").clicked() {
                    self.modal = Modal::Gallery;
                    self.code_error.clear();
                }
            });
        });
        ui.add_space(6.0);

        let bottom_space = 118.0;
        let list_h = (ui.available_height() - bottom_space).max(80.0);
        let mut action: Option<(usize, Act)> = None;
        egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
            let n = self.cfg.profiles.len();
            for i in 0..n {
                let p = self.cfg.profiles[i].clone();
                let (tex, size) = self.thumb(ui.ctx(), &p);
                let selected = self.page == Page::Crosshair && self.sel == i;
                let in_use = self.cfg.active == i;
                let r = profile_row(ui, &p.name, tex, size, selected, in_use);
                if r.clicked() {
                    action = Some((i, Act::Use));
                }
                if r.double_clicked() {
                    action = Some((i, Act::Rename));
                }
                r.context_menu(|ui| {
                    if let Some(a) = action_menu(ui, i, n, true) {
                        action = Some((i, a));
                    }
                });
            }
        });
        if let Some((i, a)) = action {
            let ctx = ui.ctx().clone();
            self.apply_action(i, a, &ctx, changed);
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).size(11.5).color(MUTED));
            ui.add_space(2.0);
            if quit_row(ui).clicked() {
                self.quit(ui.ctx());
            }
            if nav_row(ui, "Settings", Nav::Settings, self.page == Page::Settings).clicked() {
                self.page = Page::Settings;
            }
        });
    }

    /// Closes everything: the crosshair, the tray icon and this window.
    fn quit(&mut self, ctx: &egui::Context) {
        if self.dirty_since.is_some() {
            self.commit();
        }
        sys::notify(sys::MSG_QUIT);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    // ---------------------------------------------------------- crosshair page

    fn preview(&mut self, ui: &mut Ui, changed: &mut bool) {
        self.update_preview(ui.ctx());
        let ppp = ui.ctx().pixels_per_point();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 196.0), Sense::click());
        let painter = ui.painter_at(rect);
        let r = 12.0;
        if self.cfg.preview_split {
            let (left, right) = rect.split_left_right_at_fraction(0.5);
            painter.rect_filled(left, egui::Rounding { nw: r, sw: r, ne: 0.0, se: 0.0 }, SPLIT_LIGHT);
            painter.rect_filled(right, egui::Rounding { nw: 0.0, sw: 0.0, ne: r, se: r }, SPLIT_DARK);
        } else {
            let c = self.cfg.preview_colors[self.cfg.preview_color];
            painter.rect_filled(rect, r, Color32::from_rgb(c[0], c[1], c[2]));
        }
        painter.rect_stroke(rect, r, Stroke::new(1.0_f32, BORDER));
        if let Some(t) = &self.preview {
            // The texture is drawn at zoom x screen scale, in real screen
            // pixels, so it is shown 1:1 and never blown up.
            let s = t.size_vec2() / ppp;
            let c = rect.center() - s / 2.0;
            let min = pos2((c.x * ppp).round() / ppp, (c.y * ppp).round() / ppp);
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let p = &self.cfg.profiles[self.sel];
            let left = if self.peek && p.fade { p.fade_to } else { 1.0 };
            painter.image(t.id(), Rect::from_min_size(min, s), uv, Color32::WHITE.gamma_multiply(left));
            let middle = min + s / 2.0;
            if p.custom && matches!(self.tab, Tab::Shape | Tab::Color) {
                if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
                    let d = (at - middle) / self.zoom as f32;
                    self.pick_at(xh::art::pt(d.x, d.y), ui.input(|i| i.modifiers.shift || i.modifiers.command));
                }
            }
            self.draw_picked(&painter, middle);
        }

        // Background colors and zoom, under the preview.
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("Background").size(13.0).color(MUTED));
            ui.add_space(2.0);
            let n = self.cfg.preview_colors.len();
            let mut select: Option<Option<usize>> = None;
            let mut remove: Option<usize> = None;
            for i in 0..n {
                let [cr, cg, cb] = self.cfg.preview_colors[i];
                let selected = !self.cfg.preview_split && self.cfg.preview_color == i;
                let resp = swatch(ui, Color32::from_rgb(cr, cg, cb), selected, 24.0).on_hover_text("Click to use it. Right-click to remove it.");
                if resp.clicked() {
                    select = Some(Some(i));
                }
                resp.context_menu(|ui| {
                    if ui.add_enabled(n > 1, egui::Button::new(RichText::new("Remove this color").color(DANGER))).on_disabled_hover_text("Keep at least one color").clicked() {
                        remove = Some(i);
                        ui.close_menu();
                    }
                });
            }
            if split_swatch(ui, self.cfg.preview_split).on_hover_text("Half light, half dark: check both at once").clicked() {
                select = Some(None);
            }
            let can_add = n < config::MAX_PREVIEW_COLORS;
            let add = egui::Button::new(RichText::new("+").size(16.0)).rounding(12.0).min_size(vec2(24.0, 24.0));
            if ui.add_enabled(can_add, add).on_hover_text("Add a background color").on_disabled_hover_text("That's the maximum").clicked() {
                // Start from the color in use, so the picker opens somewhere sensible.
                let base = if self.cfg.preview_split { [128, 128, 128] } else { self.cfg.preview_colors[self.cfg.preview_color] };
                self.cfg.preview_colors.push(base);
                select = Some(Some(self.cfg.preview_colors.len() - 1));
                self.toast("Color added. Pick its color with the button next to +.");
            }
            if !self.cfg.preview_split {
                let i = self.cfg.preview_color;
                ui.add_space(4.0);
                ui.label(RichText::new("Edit color").size(13.0).color(MUTED));
                if egui::color_picker::color_edit_button_srgb(ui, &mut self.cfg.preview_colors[i]).on_hover_text("Change this background color").changed() {
                    *changed = true;
                }
            }
            if let Some(s) = select {
                match s {
                    Some(i) => {
                        self.cfg.preview_color = i;
                        self.cfg.preview_split = false;
                    }
                    None => self.cfg.preview_split = true,
                }
                *changed = true;
            }
            if let Some(i) = remove {
                self.cfg.preview_colors.remove(i);
                if self.cfg.preview_color >= i && self.cfg.preview_color > 0 {
                    self.cfg.preview_color -= 1;
                }
                *changed = true;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for z in [4u32, 3, 2, 1] {
                    let sel = self.zoom == z;
                    let b = egui::Button::new(RichText::new(format!("{z}x")).size(13.0).color(if sel { ON_ACCENT } else { SOFT_TEXT }))
                        .fill(if sel { ACCENT } else { CARD_HI })
                        .stroke(Stroke::NONE)
                        .rounding(7.0)
                        .min_size(vec2(34.0, 24.0));
                    let tip = if z == 1 { "Real size, exactly as on your screen" } else { "Zoomed in" };
                    if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                        self.zoom = z;
                    }
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Zoom").size(13.0).color(MUTED));
            });
        });
    }

    fn crosshair_page(&mut self, ui: &mut Ui, changed: &mut bool) {
        let n = self.cfg.profiles.len();
        let is_active = self.cfg.active == self.sel;
        let mut action: Option<Act> = None;
        let mut open = false;
        ui.horizontal(|ui| {
            let p = &mut self.cfg.profiles[self.sel];
            let edit = egui::TextEdit::singleline(&mut p.name).font(bold(22.0)).frame(false).desired_width(230.0).hint_text("Name your crosshair");
            let resp = ui.add(edit).on_hover_text("Click to rename");
            *changed |= resp.changed();
            if self.focus_name {
                resp.request_focus();
                self.focus_name = false;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let more = egui::Button::new(RichText::new("More").size(13.5)).min_size(vec2(0.0, 30.0));
                egui::menu::menu_custom_button(ui, more, |ui| {
                    if let Some(a) = action_menu(ui, self.sel, n, false) {
                        action = Some(a);
                    }
                });
                if icon_button(ui, "Redo", !self.redo.is_empty(), "Redo (Ctrl+Y)") {
                    self.pending_history = Some(History::Redo);
                }
                if icon_button(ui, "Undo", !self.undo.is_empty(), "Undo (Ctrl+Z)") {
                    self.pending_history = Some(History::Undo);
                }
                if is_active {
                    pill(ui, "On screen now");
                } else if primary(ui, "Show this one") {
                    action = Some(Act::Use);
                }
                if primary(ui, "Open in editor") {
                    open = true;
                }
            });
        });
        if let Some(a) = action {
            let ctx = ui.ctx().clone();
            self.apply_action(self.sel, a, &ctx, changed);
        }
        if open {
            self.open_editor();
        }
        ui.add_space(8.0);
        self.preview(ui, changed);
        self.peek = false;
        ui.add_space(12.0);
        seg(ui, &mut self.tab, &[(Tab::Shape, "Shape"), (Tab::Color, "Color"), (Tab::Position, "Position"), (Tab::Games, "Games")]);
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().slider_width = 200.0;
            match self.tab {
                Tab::Shape => self.tab_shape(ui, changed),
                Tab::Color => self.tab_color(ui, changed),
                Tab::Position => self.tab_position(ui, changed),
                Tab::Games => self.tab_games(ui, changed),
            }
            ui.add_space(16.0);
        });
    }

    fn tab_shape(&mut self, ui: &mut Ui, changed: &mut bool) {
        if self.cfg.profiles[self.sel].custom {
            ui.add_space(4.0);
            self.drawing_shape(ui, changed);
            return;
        }
        let p = &mut self.cfg.profiles[self.sel];
        ui.add_space(4.0);
        hint(ui, "Click the parts you want. You can combine as many as you like.");
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for part in PARTS {
                let on = *part.flag(p);
                if part_chip(ui, part, on).clicked() {
                    let f = part.flag(p);
                    *f = !*f;
                    *changed = true;
                }
            }
        });
        ui.add_space(6.0);

        if p.use_image {
            part_card(ui, "Image", "Your own PNG. It replaces the other parts while it is on.", |ui| {
                let file = if p.image_path.is_empty() { "No file chosen yet".to_string() } else { p.image_path.clone() };
                row(ui, "Picture", &file, |ui| {
                    if primary(ui, "Choose PNG...") {
                        if let Some(f) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).pick_file() {
                            p.image_path = f.display().to_string();
                            *changed = true;
                        }
                    }
                });
                row(ui, "Size", "", |ui| *changed |= slider(ui, &mut p.image_scale, 0.1..=4.0, "x"));
            });
            return;
        }
        if !(p.cross || p.dot || p.circle || p.square || p.brackets || p.chevron) {
            ui.add_space(6.0);
            ui.label(RichText::new("Nothing is selected, so the crosshair is invisible. Click a part above.").color(WARN));
            return;
        }
        if p.cross {
            part_card(ui, "Lines", "", |ui| {
                row(ui, "Length", "", |ui| *changed |= slider(ui, &mut p.cross_len, 0..=60, " px"));
                row(ui, "Thickness", "", |ui| *changed |= slider(ui, &mut p.cross_thick, 1..=12, " px"));
                row(ui, "Gap", "Empty space in the middle", |ui| *changed |= slider(ui, &mut p.cross_gap, 0..=40, " px"));
                row(ui, "Turn", "45° makes an X", |ui| *changed |= slider(ui, &mut p.rotation, -180.0..=180.0, "°"));
                row(ui, "T shape", "Hide the top line", |ui| *changed |= toggle(ui, &mut p.t_style));
                row(ui, "Taller up and down", "Give the up and down lines their own length", |ui| *changed |= toggle(ui, &mut p.cross_split));
                if p.cross_split {
                    row(ui, "Up and down length", "", |ui| *changed |= slider(ui, &mut p.cross_len_v, 0..=60, " px"));
                }
            });
        }
        if p.dot {
            part_card(ui, "Dot", "", |ui| {
                row(ui, "Size", "", |ui| *changed |= slider(ui, &mut p.dot_size, 1..=20, " px"));
                row(ui, "Round", "Off gives a square dot", |ui| *changed |= toggle(ui, &mut p.dot_round));
            });
        }
        if p.circle {
            part_card(ui, "Circle", "", |ui| {
                row(ui, "Size", "Distance from the middle", |ui| *changed |= slider(ui, &mut p.circle_radius, 2..=120, " px"));
                row(ui, "Thickness", "", |ui| *changed |= slider(ui, &mut p.circle_thick, 1..=12, " px"));
            });
        }
        if p.square {
            part_card(ui, "Square", "", |ui| {
                row(ui, "Size", "", |ui| *changed |= slider(ui, &mut p.square_size, 2..=160, " px"));
                row(ui, "Thickness", "", |ui| *changed |= slider(ui, &mut p.square_thick, 1..=12, " px"));
                row(ui, "Turn", "45° makes a diamond", |ui| *changed |= slider(ui, &mut p.square_rotation, -180.0..=180.0, "°"));
                row(ui, "Filled", "A solid block instead of a frame", |ui| *changed |= toggle(ui, &mut p.square_filled));
            });
        }
        if p.brackets {
            part_card(ui, "Corners", "", |ui| {
                row(ui, "Size", "", |ui| *changed |= slider(ui, &mut p.brackets_size, 4..=160, " px"));
                row(ui, "Corner length", "", |ui| *changed |= slider(ui, &mut p.brackets_arm, 1..=60, " px"));
                row(ui, "Thickness", "", |ui| *changed |= slider(ui, &mut p.brackets_thick, 1..=12, " px"));
                row(ui, "Roundness", "0 gives sharp corners", |ui| *changed |= slider(ui, &mut p.brackets_radius, 0..=30, " px"));
                row(ui, "Turn", "", |ui| *changed |= slider(ui, &mut p.brackets_rotation, -180.0..=180.0, "°"));
            });
        }
        if p.chevron {
            part_card(ui, "Arrow", "", |ui| {
                row(ui, "Size", "", |ui| *changed |= slider(ui, &mut p.chevron_size, 2..=40, " px"));
                row(ui, "Thickness", "", |ui| *changed |= slider(ui, &mut p.chevron_thick, 1..=12, " px"));
                row(ui, "Distance", "From the middle", |ui| *changed |= slider(ui, &mut p.chevron_offset, 0..=80, " px"));
                row(ui, "Above the middle", "Point it down from above", |ui| *changed |= toggle(ui, &mut p.chevron_flip));
            });
        }
    }

    fn tab_color(&mut self, ui: &mut Ui, changed: &mut bool) {
        ui.add_space(4.0);
        let drawn = self.cfg.profiles[self.sel].custom;
        if drawn {
            self.drawing_color(ui, changed);
        }
        let p = &mut self.cfg.profiles[self.sel];
        part_card(ui, if drawn { "Whole crosshair" } else { "Color" }, "", |ui| {
            if !drawn {
                ui.add_space(6.0);
                *changed |= swatch_row(ui, &mut p.color, &SWATCHES);
                ui.add_space(4.0);
            }
            row(ui, "See-through", "100% is fully solid", |ui| {
                let mut pct = (p.opacity * 100.0).round() as u32;
                if slider(ui, &mut pct, 5..=100, " %") {
                    p.opacity = pct as f32 / 100.0;
                    *changed = true;
                }
            });
        });
        let top = ui.cursor().min.y;
        let mut record = false;
        part_card_toggle(ui, "See-through while you press a button", "For example while you aim, so you can see what is behind it", &mut p.fade, changed, |ui, ch| {
            row(ui, "Button", "Any key or mouse button", |ui| record = loadouts::button_box(ui, &p.fade_key, 210.0));
            row(ui, "What stays visible", "0% hides it, 100% changes nothing", |ui| {
                let mut pct = (p.fade_to * 100.0).round() as u32;
                if slider(ui, &mut pct, 0..=100, " %") {
                    p.fade_to = pct as f32 / 100.0;
                    *ch = true;
                }
            });
            row(ui, "Press to switch", "On: press once to fade, again to come back. Off: hold it.", |ui| *ch |= toggle(ui, &mut p.fade_switch));
        });
        // The preview shows it while the mouse is on this card.
        let area = Rect::from_x_y_ranges(ui.max_rect().x_range(), (top + 8.0)..=ui.cursor().min.y);
        self.peek = ui.rect_contains_pointer(area);
        part_card_toggle(ui, "Outline", "A thin border that keeps it visible on any background", &mut p.outline, changed, |ui, ch| {
            row(ui, "Thickness", "", |ui| *ch |= slider(ui, &mut p.outline_thick, 1..=6, " px"));
            row(ui, "Color", "", |ui| {
                *ch |= color_button(ui, &mut p.outline_color);
                for (name, c) in [("White", [255, 255, 255]), ("Black", [0, 0, 0])] {
                    if swatch(ui, Color32::from_rgb(c[0], c[1], c[2]), p.outline_color[..3] == c, 22.0).on_hover_text(name).clicked() {
                        p.outline_color = [c[0], c[1], c[2], p.outline_color[3]];
                        *ch = true;
                    }
                }
            });
        });
        let mut glow = p.glow;
        part_card_toggle(ui, "Glow", "A soft light around it, like a neon sign", &mut glow, changed, |ui, ch| {
            row(ui, "Size", "", |ui| *ch |= slider(ui, &mut p.glow_size, 1.0..=20.0, " px"));
            row(ui, "Brightness", "", |ui| *ch |= slider(ui, &mut p.glow_strength, 0.2..=4.0, "x"));
            row(ui, "Its own color", "Off uses the color of each part", |ui| {
                *ch |= toggle(ui, &mut p.glow_own_color);
                if p.glow_own_color {
                    *ch |= color_button(ui, &mut p.glow_color);
                }
            });
        });
        p.glow = glow;
        let what = loadouts::For::Fade(self.sel);
        if p.dot && !p.use_image && !p.custom {
            part_card_toggle(ui, "Different dot color", "Make the dot stand out from the rest", &mut p.dot_own_color, changed, |ui, ch| {
                ui.add_space(6.0);
                *ch |= swatch_row(ui, &mut p.dot_color, &SWATCHES);
                ui.add_space(6.0);
            });
        }
        if record {
            self.record_button(ui.ctx(), what);
        }
    }

    fn tab_position(&mut self, ui: &mut Ui, changed: &mut bool) {
        let mut start_move = false;
        let p = &mut self.cfg.profiles[self.sel];
        ui.add_space(4.0);
        part_card(ui, "Move it with your mouse", "", |ui| {
            row(ui, "Drag it where you want", "Arrow keys move 1 pixel, Shift + arrows 10. Enter saves, Esc cancels.", |ui| {
                if primary(ui, "Move crosshair") {
                    start_move = true;
                }
            });
        });
        part_card(ui, "Exact position", "", |ui| {
            if self.mons.len() > 1 {
                row(ui, "Screen", "", |ui| {
                    let label = |i: usize, m: &sys::MonitorInfo| {
                        let name = if m.primary { "Main screen".to_string() } else { format!("Screen {}", i + 1) };
                        format!("{name}  ({}x{})", m.w(), m.h())
                    };
                    let cur = self.mons.get(p.monitor as usize).map(|m| label(p.monitor as usize, m)).unwrap_or_else(|| "Main screen".into());
                    egui::ComboBox::from_id_salt("monitor").width(220.0).selected_text(cur).show_ui(ui, |ui| {
                        for (i, m) in self.mons.iter().enumerate() {
                            *changed |= ui.selectable_value(&mut p.monitor, i as u32, label(i, m)).changed();
                        }
                    });
                });
            }
            row(ui, "Left / right", "Pixels from the middle of the screen. Negative is left.", |ui| {
                *changed |= ui.add(egui::DragValue::new(&mut p.offset_x).speed(0.5).suffix(" px")).changed();
            });
            row(ui, "Up / down", "Negative is up", |ui| {
                *changed |= ui.add(egui::DragValue::new(&mut p.offset_y).speed(0.5).suffix(" px")).changed();
            });
            row(ui, "Back to the middle", "Exactly in the center of the screen", |ui| {
                let centered = p.offset_x == 0 && p.offset_y == 0;
                if ui.add_enabled(!centered, egui::Button::new("Center it")).clicked() {
                    p.offset_x = 0;
                    p.offset_y = 0;
                    *changed = true;
                }
            });
        });
        if start_move {
            // Make sure the overlay has this crosshair before moving it.
            self.cfg.active = self.sel;
            self.dirty_since = Some(Instant::now() - Duration::from_secs(1));
            self.flush(false, ui.ctx());
            sys::notify(sys::MSG_DRAG);
        }
    }

    fn tab_games(&mut self, ui: &mut Ui, changed: &mut bool) {
        ui.add_space(4.0);
        hint(ui, "Pinpoint switches to this crosshair by itself when one of these games is in front. It only looks at the program name; the game itself is never touched.");
        ui.add_space(6.0);
        if !self.cfg.auto_switch {
            let mut turn_on = false;
            banner(ui, false, "Switching per game is turned off, so this list is not used right now.", |ui| {
                if primary(ui, "Turn on") {
                    turn_on = true;
                }
            });
            if turn_on {
                self.cfg.auto_switch = true;
                *changed = true;
            }
            ui.add_space(6.0);
        }
        let games = &mut self.cfg.profiles[self.sel].games;
        *changed |= loadouts::games_cards(ui, "Games for this crosshair", games, &mut self.running, &mut self.new_game);
        card(ui, |ui| {
            row(ui, "Only show the crosshair in my games", "For all crosshairs. It hides on your desktop and in other apps.", |ui| *changed |= toggle(ui, &mut self.cfg.hide_outside_games));
        });
    }

    // ---------------------------------------------------------- settings page

    fn settings_page(&mut self, ui: &mut Ui, changed: &mut bool) {
        ui.label(RichText::new("Settings").font(bold(24.0)).color(TEXT));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            caption(ui, "Crosshair");
            card(ui, |ui| {
                row(ui, "Show the crosshair", "Remembered after a restart", |ui| *changed |= toggle(ui, &mut self.cfg.enabled));
                row(ui, "Keep it above the game", "Leave this on unless the crosshair flickers", |ui| *changed |= toggle(ui, &mut self.cfg.keep_on_top));
            });

            caption(ui, "Opening Pinpoint");
            let mut shortcut_change: Option<(Place, bool)> = None;
            card(ui, |ui| {
                let in_menu = format!("Shortcut in the {}", sys::APP_MENU);
                for (i, place) in PLACES.iter().enumerate().filter(|_| sys::SHORTCUTS) {
                    let (title, sub) = match place {
                        Place::Desktop => ("Shortcut on the desktop", "Double-click it to open Pinpoint"),
                        Place::StartMenu => (in_menu.as_str(), sys::APP_MENU_HINT),
                    };
                    let mut on = self.shortcuts[i].has_current();
                    row(ui, title, sub, |ui| {
                        if toggle(ui, &mut on) {
                            shortcut_change = Some((*place, on));
                        }
                    });
                }
                row(ui, sys::AUTOSTART, "Starts quietly in the tray when you log in", |ui| {
                    if toggle(ui, &mut self.autostart) {
                        sys::set_autostart(self.autostart, &own_exe());
                    }
                });
                row(ui, &format!("Open this window when I start {APP_NAME}"), &format!("\"{}\" always stays in the tray", sys::AUTOSTART), |ui| *changed |= toggle(ui, &mut self.cfg.open_settings_on_start));
            });
            if let Some((place, on)) = shortcut_change {
                let exe = own_exe();
                if on {
                    if let Err(e) = shortcut::add(place, &exe) {
                        self.toast(e);
                    }
                } else {
                    shortcut::remove(place, &exe);
                }
                self.cfg.shortcuts_asked = true;
                *changed = true;
                self.refresh_shortcuts();
            }

            caption(ui, "Drawing");
            card(ui, |ui| {
                row(ui, "Change matching parts together", editor::TOGETHER_TIP, |ui| *changed |= toggle(ui, &mut self.cfg.change_together));
            });

            caption(ui, "Games");
            card(ui, |ui| {
                row(ui, "Switch crosshair per game", "Uses the Games tab of each crosshair", |ui| *changed |= toggle(ui, &mut self.cfg.auto_switch));
                row(ui, "Only show in my games", "Hide the crosshair everywhere else", |ui| *changed |= toggle(ui, &mut self.cfg.hide_outside_games));
            });

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("SHORTCUTS").font(bold(11.0)).color(MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.cfg.hotkeys != Hotkeys::default() && ui.small_button("Reset to default").clicked() {
                        self.cfg.hotkeys = Hotkeys::default();
                        *changed = true;
                    }
                });
            });
            ui.add_space(2.0);
            if let Some(note) = sys::hotkey_note() {
                hint(ui, note);
                ui.add_space(4.0);
            }
            let hk = &mut self.cfg.hotkeys;
            let listening = &mut self.listening;
            card(ui, |ui| {
                hotkey_row(ui, "Show / hide", "Turn the crosshair on or off", &mut hk.toggle, listening, changed);
                hotkey_row(ui, "Next crosshair", "Go through your crosshairs", &mut hk.next, listening, changed);
                hotkey_row(ui, "Move crosshair", "Drag it, or use the arrow keys", &mut hk.drag, listening, changed);
                hotkey_row(ui, &format!("Open {APP_NAME}"), "Open this window from anywhere", &mut hk.settings, listening, changed);
            });
            if self.listening.is_some() {
                ui.add_space(6.0);
                ui.label(RichText::new("Press the new shortcut now, for example Ctrl + Alt + F5. Esc cancels.").size(12.5).color(ACCENT));
            }

            caption(ui, "Backup");
            card(ui, |ui| {
                row(ui, "Save a backup", "All your crosshairs and loadouts in one file", |ui| {
                    if ui.button("Save...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().set_file_name(format!("{APP_NAME} backup.toml")).add_filter("Pinpoint backup", &["toml"]).save_file() {
                            match std::fs::write(&path, config::backup_text(&self.cfg.profiles, &self.cfg.loadouts)) {
                                Ok(()) => self.toast(format!("Saved {} crosshairs", self.cfg.profiles.len())),
                                Err(e) => self.toast(format!("Could not save the backup: {e}")),
                            }
                        }
                    }
                });
                row(ui, "Load a backup", "Adds the crosshairs and loadouts from a backup file", |ui| {
                    if ui.button("Load...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Pinpoint backup", &["toml"]).pick_file() {
                            match std::fs::read_to_string(&path).ok().and_then(|t| config::read_backup(&t)) {
                                Some(set) => {
                                    let count = set.profiles.len();
                                    self.cfg.adopt(set, false);
                                    *changed = true;
                                    self.toast(format!("Added {count} crosshairs"));
                                }
                                None => self.toast("That file is not a Pinpoint backup"),
                            }
                        }
                    }
                });
            });

            caption(ui, "Updates");
            let mut check_now = false;
            let mut install_now = false;
            card(ui, |ui| {
                row(ui, "Check for updates", "Asks GitHub once when this window opens. Nothing is downloaded until you press Update.", |ui| *changed |= toggle(ui, &mut self.cfg.check_updates));
                let status = match &self.upd {
                    Upd::Idle => "Not checked yet".to_string(),
                    Upd::Checking => "Checking...".to_string(),
                    Upd::Latest => "You have the newest version".to_string(),
                    Upd::Installing => "Updating...".to_string(),
                    Upd::Available(r) => format!("Version {} is available", r.version),
                    Upd::Failed(e) => format!("Could not check: {e}"),
                };
                row(ui, &format!("{APP_NAME} {}", env!("CARGO_PKG_VERSION")), &status, |ui| {
                    if let Upd::Available(_) = self.upd {
                        if primary(ui, "Update") {
                            install_now = true;
                        }
                    } else if ui.add_enabled(!matches!(self.upd, Upd::Checking | Upd::Installing), egui::Button::new("Check now")).clicked() {
                        check_now = true;
                    }
                });
            });
            if check_now {
                self.spawn_check(ui.ctx());
            }
            if install_now {
                self.start_update(ui.ctx());
            }

            caption(ui, "Safety and privacy");
            card(ui, |ui| {
                row(ui, "Only draws a window", "No injection, no game hooks, no memory reading, no screen capture, no keyboard or mouse hooks.", |_| {});
                row(ui, "Your keys stay yours", "For loadouts and see-through, Pinpoint only checks whether the buttons you recorded are down. It never sees or stores what you type.", |_| {});
                row(ui, "No data leaves your PC", "Pinpoint only goes online to look for updates on GitHub, and to download one when you press Update.", |_| {});
                row(ui, "Borderless or windowed games", "An overlay can't draw over exclusive fullscreen.", |_| {});
                row(ui, "Check the rules of your game", "Some games or tournaments don't allow crosshair overlays.", |_| {});
            });

            caption(ui, "About");
            let mut show_welcome = false;
            let mut show_news = false;
            let mut quit = false;
            card(ui, |ui| {
                row(ui, "Settings folder", "Where your crosshairs are stored", |ui| {
                    if ui.button("Open").clicked() {
                        sys::open_folder(&config::dir());
                    }
                });
                row(ui, "Source code", "Free and open source (Apache 2.0)", |ui| {
                    if ui.button("GitHub").clicked() {
                        sys::open_url(update::PROJECT_PAGE);
                    }
                });
                row(ui, "Quick tour", "Show the welcome screen again", |ui| {
                    if ui.button("Show").clicked() {
                        show_welcome = true;
                    }
                });
                row(ui, "What's new", "The newest features", |ui| show_news = ui.button("Show").clicked());
                row(ui, &format!("Quit {APP_NAME}"), "Stops the crosshair and closes everything. Start it again with your shortcut or the exe.", |ui| {
                    if ui.button(RichText::new("Quit").color(DANGER)).clicked() {
                        quit = true;
                    }
                });
            });
            if show_news {
                self.modal = Modal::News;
            }
            if show_welcome {
                self.modal = Modal::Welcome;
            }
            if quit {
                self.quit(ui.ctx());
            }
            ui.add_space(16.0);
        });
    }

    // ---------------------------------------------------------- modals

    fn gallery(&mut self, ctx: &egui::Context, changed: &mut bool) {
        let mut close = false;
        let mut add: Option<Profile> = None;
        let mut import = false;
        let mut explore = false;
        let presets = config::presets();
        let thumbs: Vec<(egui::TextureId, egui::Vec2)> = presets.iter().map(|p| self.thumb(ctx, p)).collect();
        close |= modal(ctx, "gallery", 680.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Add a crosshair").font(bold(22.0)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                    if primary(ui, "Explore 10,000 more") {
                        explore = true;
                    }
                });
            });
            ui.label(RichText::new("Pick one to start with. You can change everything afterwards.").color(MUTED));
            ui.add_space(10.0);
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                    if gallery_tile(ui, "Start empty", None).clicked() {
                        add = Some(Profile { name: "My crosshair".into(), ..Profile::default() });
                    }
                    for (p, t) in presets.iter().zip(&thumbs) {
                        if gallery_tile(ui, &p.name, Some(*t)).clicked() {
                            add = Some(p.clone());
                        }
                    }
                });
            });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("Got a code?").font(bold(15.0)).color(TEXT));
            ui.label(RichText::new("Paste a Pinpoint code (crosshair or loadout) or a Valorant crosshair code.").size(12.5).color(MUTED));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let resp = ui.add(egui::TextEdit::singleline(&mut self.code_text).hint_text("XH1:...  or  0;P;c;5;...").desired_width(500.0));
                if resp.changed() {
                    self.code_error.clear();
                }
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (primary(ui, "Add") || enter) && !self.code_text.trim().is_empty() {
                    import = true;
                }
            });
            if !self.code_error.is_empty() {
                ui.label(RichText::new(&self.code_error).size(12.5).color(DANGER));
            }
        });
        if let Some(p) = add {
            let name = p.name.clone();
            self.add_profile(p, changed);
            self.modal = Modal::None;
            self.toast(format!("Added \"{name}\""));
        } else if explore {
            self.modal = Modal::None;
            self.page = Page::Explorer;
        } else if import {
            self.import_code(changed);
        } else if close {
            self.modal = Modal::None;
        }
    }

    fn welcome(&mut self, ctx: &egui::Context, changed: &mut bool) {
        let mut done = false;
        let logo = self.logo.id();
        let hk = self.cfg.hotkeys.clone();
        let ask_shortcuts = self.want_shortcut.iter().any(|w| *w) || self.shortcuts.iter().any(|f| !f.other_copy.is_empty());
        // Clicking outside or Esc closes it without making shortcuts; the
        // question then comes back on its own next time.
        let dismissed = modal(ctx, "welcome", 520.0, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new((logo, vec2(48.0, 48.0))));
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("Welcome to {APP_NAME}")).font(bold(22.0)).color(TEXT));
                    ui.label(RichText::new("Your crosshair is already in the middle of your screen.").color(MUTED));
                });
            });
            ui.add_space(14.0);
            for (n, text) in [
                ("1", "Pick a crosshair on the left, or press + Add for more."),
                ("2", "Change it with Shape, Color and Position. It updates live."),
                (
                    "3",
                    sys::TRAY_HINT,
                ),
            ] {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 12.0, ACCENT_SOFT);
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, n, bold(13.0), ACCENT);
                    ui.add(egui::Label::new(RichText::new(text).color(SOFT_TEXT)).wrap());
                });
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
            ui.label(RichText::new("SHORTCUTS, FROM ANYWHERE").font(bold(11.0)).color(MUTED));
            ui.add_space(2.0);
            egui::Frame::none().fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).rounding(12.0).inner_margin(egui::Margin::symmetric(16.0, 10.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::Grid::new("welcome_keys").num_columns(4).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                    let open = format!("Open {APP_NAME}");
                    let keys = [("Show / hide", &hk.toggle), ("Next crosshair", &hk.next), ("Move it", &hk.drag), (open.as_str(), &hk.settings)];
                    for (i, (name, h)) in keys.iter().enumerate() {
                        ui.label(RichText::new(*name).size(13.5).color(SOFT_TEXT));
                        keycap(ui, &hotkey_text(h));
                        if i % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
            });
            if ask_shortcuts {
                ui.add_space(12.0);
                ui.label(RichText::new("QUICK ACCESS").font(bold(11.0)).color(MUTED));
                ui.add_space(2.0);
                self.shortcut_choices(ui);
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Tip: run your game in Borderless or Windowed mode, otherwise the crosshair can't show on top.").size(12.5).color(MUTED));
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "Got it") {
                    done = true;
                }
            });
        });
        if done && ask_shortcuts {
            self.apply_shortcut_choices(changed);
        }
        if done || dismissed {
            self.modal = if self.cfg.news_seen < config::NEWS { Modal::News } else { Modal::None };
            if !self.cfg.welcome_done {
                self.cfg.welcome_done = true;
                *changed = true;
            }
        }
    }

    fn banners(&mut self, ui: &mut Ui) {
        if let Upd::Installing = self.upd {
            banner(ui, false, "Updating. Pinpoint restarts by itself in a moment...", |ui| {
                ui.spinner();
            });
            ui.add_space(8.0);
        }
        if let (Upd::Available(new), false) = (&self.upd, self.upd_hidden) {
            let text = match &self.upd_error {
                Some(e) => format!("The update did not work. {e}"),
                None => format!("{APP_NAME} {} is out. You have {}.", new.version, env!("CARGO_PKG_VERSION")),
            };
            let (mut later, mut go) = (false, false);
            banner(ui, self.upd_error.is_some(), &text, |ui| {
                later = ui.button("Later").clicked();
                go = primary(ui, if self.upd_error.is_some() { "Try again" } else { "Update" });
                let page = if self.upd_error.is_some() { "Download page" } else { "What's new" };
                if ui.button(page).clicked() {
                    sys::open_url(update::RELEASES_PAGE);
                }
            });
            self.upd_hidden |= later;
            if go {
                self.start_update(ui.ctx());
            }
            ui.add_space(8.0);
        }
        if self.modal == Modal::None && self.shortcuts.iter().any(|f| !f.other_copy.is_empty()) {
            let mut fix = false;
            banner(ui, true, "A shortcut still opens an older copy of the app.", |ui| {
                if primary(ui, "Update it") {
                    fix = true;
                }
            });
            if fix {
                let exe = own_exe();
                let result: Result<usize, String> = PLACES.iter().map(|p| shortcut::update_other_copies(*p, &exe)).sum();
                match result {
                    Ok(n) => self.toast(format!("Updated {n} shortcut{}", if n == 1 { "" } else { "s" })),
                    Err(e) => self.toast(e),
                }
                self.refresh_shortcuts();
            }
            ui.add_space(8.0);
        }
        if self.autostart && sys::autostart_points_elsewhere(&own_exe()) {
            let mut fix = false;
            banner(ui, true, &format!("\"{}\" still starts an older copy of the app.", sys::AUTOSTART), |ui| {
                if primary(ui, "Use this one") {
                    fix = true;
                }
            });
            if fix {
                sys::set_autostart(true, &own_exe());
                self.toast(format!("\"{}\" now uses this copy", sys::AUTOSTART));
            }
            ui.add_space(8.0);
        }
        if !self.daemon_running {
            banner(ui, true, "The crosshair isn't running, so nothing shows on your screen.", |ui| {
                if primary(ui, "Start it") {
                    let _ = std::process::Command::new(own_exe()).arg("--background").spawn();
                }
            });
            ui.add_space(8.0);
        }
    }
}

// -------------------------------------------------------------------- widgets

fn place_name(p: Place) -> &'static str {
    match p {
        Place::Desktop => "desktop",
        Place::StartMenu => sys::APP_MENU,
    }
}

fn caption(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(text.to_uppercase()).font(bold(11.0)).color(MUTED));
    ui.add_space(2.0);
}

fn hint(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(13.0).color(MUTED)).wrap());
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(12.0)
        .inner_margin(egui::Margin::symmetric(16.0, 4.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.data_mut(|d| d.insert_temp(egui::Id::new("row_first"), true));
            add(ui);
        });
}

/// A card with a bold title line, for one part of the crosshair.
fn part_card(ui: &mut Ui, title: &str, sub: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(8.0);
    card(ui, |ui| {
        ui.add_space(10.0);
        ui.label(RichText::new(title).font(bold(15.5)).color(TEXT));
        if !sub.is_empty() {
            ui.label(RichText::new(sub).size(12.5).color(MUTED));
        }
        ui.add_space(2.0);
        add(ui);
        ui.add_space(4.0);
    });
}

/// A card whose title has an on/off switch. The body only shows while on.
fn part_card_toggle(ui: &mut Ui, title: &str, sub: &str, on: &mut bool, changed: &mut bool, body: impl FnOnce(&mut Ui, &mut bool)) {
    ui.add_space(8.0);
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(50.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(8.0);
                ui.label(RichText::new(title).font(bold(15.5)).color(TEXT));
                ui.label(RichText::new(sub).size(12.5).color(MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| *changed |= toggle(ui, on));
        });
        if *on {
            body(ui, changed);
        }
        ui.add_space(4.0);
    });
}

/// A settings row: title and description on the left, controls on the right.
/// Controls are added right to left.
fn row(ui: &mut Ui, title: &str, sub: &str, add: impl FnOnce(&mut Ui)) {
    let id = egui::Id::new("row_first");
    let first = ui.data_mut(|d| d.get_temp::<bool>(id).unwrap_or(true));
    if !first {
        ui.add(egui::Separator::default().spacing(2.0));
    }
    ui.data_mut(|d| d.insert_temp(id, false));
    ui.horizontal(|ui| {
        ui.set_min_height(44.0);
        let text_w = (ui.available_width() * 0.5).max(160.0);
        ui.allocate_ui_with_layout(vec2(text_w, 44.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(if sub.is_empty() { 12.0 } else { 5.0 });
            ui.label(RichText::new(title).size(14.5).color(TEXT));
            if !sub.is_empty() {
                ui.add(egui::Label::new(RichText::new(sub).size(12.0).color(MUTED)).wrap());
            }
            ui.add_space(4.0);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), add);
    });
}

fn toggle(ui: &mut Ui, on: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let track = Color32::from_rgb(56, 58, 70).lerp_to_gamma(ACCENT, t);
    ui.painter().rect_filled(rect, 12.0, track);
    let x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    ui.painter().circle_filled(pos2(x, rect.center().y), 9.0, if *on { ON_ACCENT } else { Color32::WHITE });
    changed
}

fn seg<T: PartialEq + Copy>(ui: &mut Ui, cur: &mut T, opts: &[(T, &str)]) -> bool {
    let mut changed = false;
    egui::Frame::none()
        .fill(INPUT)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(10.0)
        .inner_margin(egui::Margin::same(3.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (v, label) in opts {
                    let sel = *cur == *v;
                    let text = RichText::new(*label).font(bold(14.0)).color(if sel { TEXT } else { MUTED });
                    let b = egui::Button::new(text).fill(if sel { CARD_HI } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).rounding(8.0).min_size(vec2(96.0, 30.0));
                    if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !sel {
                        *cur = *v;
                        changed = true;
                    }
                }
            });
        });
    changed
}

fn primary(ui: &mut Ui, text: &str) -> bool {
    let b = egui::Button::new(RichText::new(text).color(ON_ACCENT).font(bold(14.0))).fill(ACCENT).stroke(Stroke::NONE).rounding(8.0).min_size(vec2(0.0, 30.0));
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn icon_button(ui: &mut Ui, text: &str, enabled: bool, tip: &str) -> bool {
    let b = egui::Button::new(RichText::new(text).size(13.5)).min_size(vec2(0.0, 30.0));
    ui.add_enabled(enabled, b).on_hover_text(tip).on_disabled_hover_text(tip).clicked()
}

fn banner(ui: &mut Ui, warn: bool, text: &str, add: impl FnOnce(&mut Ui)) {
    let (fill, stroke, color) = if warn {
        (Color32::from_rgb(46, 36, 16), Color32::from_rgb(112, 84, 30), WARN)
    } else {
        (ACCENT_SOFT, Color32::from_rgb(40, 110, 86), Color32::from_rgb(170, 245, 214))
    };
    egui::Frame::none().fill(fill).stroke(Stroke::new(1.0_f32, stroke)).rounding(10.0).inner_margin(egui::Margin::symmetric(12.0, 6.0)).show(ui, |ui| {
        let size = vec2(ui.available_width(), 36.0);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            add(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
            });
        });
    });
}

fn pill(ui: &mut Ui, text: &str) {
    egui::Frame::none().fill(ACCENT_SOFT).stroke(Stroke::new(1.0_f32, Color32::from_rgb(40, 110, 86))).rounding(15.0).inner_margin(egui::Margin::symmetric(12.0, 1.0)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, ACCENT);
            ui.label(RichText::new(text).font(bold(13.0)).color(ACCENT));
        });
    });
}

fn keycap(ui: &mut Ui, text: &str) {
    egui::Frame::none().fill(INPUT).stroke(Stroke::new(1.0_f32, BORDER)).rounding(7.0).inner_margin(egui::Margin::symmetric(10.0, 2.0)).show(ui, |ui| {
        ui.label(RichText::new(text).font(bold(13.0)).color(SOFT_TEXT));
    });
}

fn slider<N: egui::emath::Numeric>(ui: &mut Ui, v: &mut N, range: RangeInclusive<N>, suffix: &str) -> bool {
    // Rows lay out right to left; keep the slider itself left to right so
    // the value box sits after the rail.
    let width = ui.spacing().slider_width + 96.0;
    ui.allocate_ui_with_layout(vec2(width, 28.0), Layout::left_to_right(Align::Center), |ui| ui.add(egui::Slider::new(v, range).suffix(suffix).trailing_fill(true)).changed()).inner
}

/// The "half light, half dark" background choice.
fn split_swatch(ui: &mut Ui, selected: bool) -> egui::Response {
    let size = 24.0;
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let c = r.center();
    let rad = size / 2.0 - 2.0;
    p.circle_filled(c, rad, SPLIT_DARK);
    p.with_clip_rect(Rect::from_min_max(pos2(c.x - rad - 1.0, c.y - rad - 1.0), pos2(c.x, c.y + rad + 1.0))).circle_filled(c, rad, SPLIT_LIGHT);
    p.circle_stroke(c, rad, Stroke::new(1.0_f32, Color32::from_rgb(70, 72, 84)));
    if selected {
        p.circle_stroke(c, size / 2.0 + 1.0, Stroke::new(2.0_f32, TEXT));
    } else if resp.hovered() {
        p.circle_stroke(c, size / 2.0 + 1.0, Stroke::new(1.0_f32, MUTED));
    }
    resp
}

fn swatch(ui: &mut Ui, c: Color32, selected: bool, size: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    p.circle_filled(r.center(), size / 2.0 - 2.0, c);
    p.circle_stroke(r.center(), size / 2.0 - 2.0, Stroke::new(1.0_f32, Color32::from_rgb(70, 72, 84)));
    if selected {
        p.circle_stroke(r.center(), size / 2.0 + 1.0, Stroke::new(2.0_f32, TEXT));
    } else if resp.hovered() {
        p.circle_stroke(r.center(), size / 2.0 + 1.0, Stroke::new(1.0_f32, MUTED));
    }
    resp
}

/// One-click colors plus a "Custom" picker. Keeps the current alpha.
fn swatch_row(ui: &mut Ui, color: &mut [u8; 4], colors: &[(&str, [u8; 3])]) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (name, c) in colors {
            if swatch(ui, Color32::from_rgb(c[0], c[1], c[2]), color[..3] == c[..], 30.0).on_hover_text(*name).clicked() {
                *color = [c[0], c[1], c[2], color[3]];
                changed = true;
            }
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Custom").size(13.0).color(MUTED));
        changed |= color_button(ui, color);
    });
    changed
}

fn color_button(ui: &mut Ui, color: &mut [u8; 4]) -> bool {
    let mut c = c32(*color);
    let changed = egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).on_hover_text("Pick any color").changed();
    if changed {
        let n = from32(c);
        *color = [n[0], n[1], n[2], color[3]];
    }
    changed
}

fn draw_part_icon(p: &egui::Painter, c: Pos2, part: Part, col: Color32) {
    let s = Stroke::new(2.2_f32, col);
    match part {
        Part::Cross => {
            for (dx, dy) in [(1.0_f32, 0.0_f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                p.line_segment([c + vec2(dx * 4.0, dy * 4.0), c + vec2(dx * 12.0, dy * 12.0)], s);
            }
        }
        Part::Dot => {
            p.circle_filled(c, 4.5, col);
        }
        Part::Circle => {
            p.circle_stroke(c, 10.0, s);
        }
        Part::Square => {
            p.rect_stroke(Rect::from_center_size(c, vec2(20.0, 20.0)), 2.0, s);
        }
        Part::Corners => {
            let (h, a) = (11.0, 6.0);
            for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let k = c + vec2(sx * h, sy * h);
                p.line_segment([k, k + vec2(-sx * a, 0.0)], s);
                p.line_segment([k, k + vec2(0.0, -sy * a)], s);
            }
        }
        Part::Chevron => {
            p.line_segment([c + vec2(-9.0, 6.0), c + vec2(0.0, -4.0)], s);
            p.line_segment([c + vec2(0.0, -4.0), c + vec2(9.0, 6.0)], s);
        }
        Part::Image => {
            let r = Rect::from_center_size(c, vec2(24.0, 18.0));
            p.rect_stroke(r, 3.0, s);
            p.circle_filled(r.left_top() + vec2(7.0, 6.0), 2.2, col);
            p.line_segment([r.left_bottom() + vec2(3.0, -3.0), r.center() + vec2(0.0, 1.0)], s);
            p.line_segment([r.center() + vec2(0.0, 1.0), r.right_bottom() + vec2(-3.0, -3.0)], s);
        }
    }
}

fn part_chip(ui: &mut Ui, part: Part, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(82.0, 72.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if on { "Click to remove" } else { "Click to add" });
    let painter = ui.painter();
    let fill = if on { ACCENT_SOFT } else if resp.hovered() { CARD_HI } else { CARD };
    let stroke = if on { Stroke::new(1.5_f32, ACCENT) } else { Stroke::new(1.0_f32, BORDER) };
    painter.rect_filled(rect, 12.0, fill);
    painter.rect_stroke(rect, 12.0, stroke);
    draw_part_icon(painter, pos2(rect.center().x, rect.top() + 28.0), part, if on { ACCENT } else { SOFT_TEXT });
    painter.text(pos2(rect.center().x, rect.bottom() - 14.0), Align2::CENTER_CENTER, part.label(), FontId::proportional(13.0), if on { TEXT } else { MUTED });
    if on {
        let c = rect.right_top() + vec2(-12.0, 12.0);
        painter.circle_filled(c, 7.0, ACCENT);
        let s = Stroke::new(1.6_f32, ON_ACCENT);
        painter.line_segment([c + vec2(-3.2, 0.2), c + vec2(-0.8, 2.6)], s);
        painter.line_segment([c + vec2(-0.8, 2.6), c + vec2(3.4, -2.4)], s);
    }
    resp
}

/// Draws a rendered crosshair centered in `rect`, scaled to fit.
fn draw_thumb(painter: &egui::Painter, rect: Rect, tex: egui::TextureId, size: egui::Vec2) {
    // Whole-pixel scales keep small crosshairs sharp. Everything that fits is
    // shown at the same scale, so sizes can be compared at a glance.
    let fit = rect.width().min(rect.height()) * 0.86;
    let biggest = size.x.max(size.y).max(1.0);
    let room = fit / biggest;
    let scale = if room >= 2.0 && rect.height() > 50.0 { 2.0 } else if room >= 1.0 { 1.0 } else { room };
    let s = size * scale;
    let min = (rect.center() - s / 2.0).round();
    painter.image(tex, Rect::from_min_size(min, s), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

fn profile_row(ui: &mut Ui, name: &str, tex: egui::TextureId, size: egui::Vec2, selected: bool, in_use: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 10.0, CARD_HI);
    } else if resp.hovered() {
        painter.rect_filled(rect, 10.0, Color32::from_rgb(26, 27, 34));
    }
    let tr = Rect::from_min_size(rect.left_top() + vec2(6.0, 6.0), vec2(36.0, 36.0));
    painter.rect_filled(tr, 8.0, Color32::from_rgb(12, 13, 16));
    draw_thumb(&painter.with_clip_rect(tr), tr, tex, size);
    let x = tr.right() + 10.0;
    let max_w = rect.right() - x - 8.0;
    let galley = painter.layout_no_wrap(name.to_string(), FontId::proportional(14.5), if selected { TEXT } else { SOFT_TEXT });
    let name_y = if in_use { rect.center().y - 8.0 } else { rect.center().y };
    let clip = Rect::from_min_max(pos2(x, rect.top()), pos2(x + max_w, rect.bottom()));
    painter.with_clip_rect(clip).galley(pos2(x, name_y - galley.size().y / 2.0), galley, TEXT);
    if in_use {
        painter.circle_filled(pos2(x + 3.5, rect.center().y + 10.0), 3.5, ACCENT);
        painter.text(pos2(x + 11.0, rect.center().y + 10.0), Align2::LEFT_CENTER, "On screen", FontId::proportional(11.5), ACCENT);
    }
    resp
}

fn gallery_tile(ui: &mut Ui, name: &str, thumb: Option<(egui::TextureId, egui::Vec2)>) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(127.0, 112.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter();
    let hovered = resp.hovered();
    painter.rect_filled(rect, 12.0, if hovered { CARD_HI } else { CARD });
    painter.rect_stroke(rect, 12.0, Stroke::new(if hovered { 1.5_f32 } else { 1.0_f32 }, if hovered { ACCENT } else { BORDER }));
    let tr = Rect::from_min_size(rect.left_top() + vec2(10.0, 10.0), vec2(rect.width() - 20.0, 66.0));
    painter.rect_filled(tr, 8.0, Color32::from_rgb(12, 13, 16));
    match thumb {
        Some((tex, size)) => draw_thumb(&painter.with_clip_rect(tr), tr, tex, size),
        None => {
            let s = Stroke::new(2.0_f32, MUTED);
            painter.line_segment([tr.center() - vec2(9.0, 0.0), tr.center() + vec2(9.0, 0.0)], s);
            painter.line_segment([tr.center() - vec2(0.0, 9.0), tr.center() + vec2(0.0, 9.0)], s);
        }
    }
    painter.text(pos2(rect.center().x, rect.bottom() - 17.0), Align2::CENTER_CENTER, name, FontId::proportional(13.0), if hovered { TEXT } else { SOFT_TEXT });
    resp
}

#[derive(Clone, Copy, PartialEq)]
enum Nav {
    Explorer,
    Editor,
    Loadouts,
    Settings,
}

fn nav_row(ui: &mut Ui, text: &str, icon: Nav, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 10.0, CARD_HI);
    } else if resp.hovered() {
        painter.rect_filled(rect, 10.0, Color32::from_rgb(26, 27, 34));
    }
    let c = rect.left_center() + vec2(18.0, 0.0);
    let col = if selected { TEXT } else { SOFT_TEXT };
    let s = Stroke::new(2.0_f32, col);
    match icon {
        Nav::Explorer => {
            for (x, y) in [(-4.0, -4.0), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)] {
                painter.rect_filled(Rect::from_center_size(c + vec2(x, y), vec2(6.0, 6.0)), 1.5, col);
            }
        }
        Nav::Editor => {
            let v = [(-7.0, 7.0), (-5.5, 2.5), (4.5, -7.5), (7.5, -4.5), (-2.5, 5.5), (-7.0, 7.0)];
            painter.add(egui::Shape::line(v.iter().map(|(x, y)| c + vec2(*x, *y)).collect::<Vec<_>>(), s));
        }
        Nav::Loadouts => {
            // Three keys, one of them pressed.
            for (x, full) in [(-6.5, true), (0.0, false), (6.5, false)] {
                let key = Rect::from_center_size(c + vec2(x, 0.0), vec2(5.0, 12.0));
                painter.rect(key, 1.5, if full { col } else { Color32::TRANSPARENT }, Stroke::new(1.5_f32, col));
            }
        }
        Nav::Settings => {
            // Small gear made of a ring and spokes.
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                painter.line_segment([c + d * 5.0, c + d * 8.0], Stroke::new(2.4_f32, col));
            }
            painter.circle_stroke(c, 5.0, s);
        }
    }
    painter.text(rect.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(14.5), col);
    resp
}

/// "Quit Pinpoint": a power symbol in red, so it doesn't look like Settings.
fn quit_row(ui: &mut Ui) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("Stop the crosshair and close {APP_NAME} completely"));
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, 10.0, Color32::from_rgb(52, 26, 28));
    }
    let col = if resp.hovered() { Color32::from_rgb(255, 150, 150) } else { DANGER };
    let c = rect.left_center() + vec2(18.0, 0.0);
    // Power symbol: an open ring with a line through the gap.
    let s = Stroke::new(2.0_f32, col);
    let rad = 6.5;
    // From 130° round the bottom to 410°, leaving a gap at the top (90°).
    let steps = 24;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|k| {
            let deg = 130.0 + 280.0 * k as f32 / steps as f32;
            let a = deg.to_radians();
            c + vec2(a.cos() * rad, -a.sin() * rad)
        })
        .collect();
    painter.add(egui::Shape::line(pts, s));
    painter.line_segment([c + vec2(0.0, -8.5), c + vec2(0.0, -1.5)], s);
    painter.text(rect.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, format!("Quit {APP_NAME}"), FontId::proportional(14.5), col);
    resp
}

/// Actions for one crosshair, used by the right-click menu and the More button.
fn action_menu(ui: &mut Ui, i: usize, n: usize, with_use: bool) -> Option<Act> {
    ui.set_min_width(180.0);
    let mut pick = None;
    if with_use && ui.button("Show on screen").clicked() {
        pick = Some(Act::Use);
    }
    if ui.button("Rename").clicked() {
        pick = Some(Act::Rename);
    }
    if ui.button("Duplicate").clicked() {
        pick = Some(Act::Duplicate);
    }
    if ui.button("Copy share code").on_hover_text("Send it to a friend").clicked() {
        pick = Some(Act::Copy);
    }
    ui.separator();
    if ui.add_enabled(i > 0, egui::Button::new("Move up")).clicked() {
        pick = Some(Act::Up);
    }
    if ui.add_enabled(i + 1 < n, egui::Button::new("Move down")).clicked() {
        pick = Some(Act::Down);
    }
    ui.separator();
    if ui.add_enabled(n > 1, egui::Button::new(RichText::new("Delete").color(DANGER))).on_disabled_hover_text("You need at least one crosshair").clicked() {
        pick = Some(Act::Delete);
    }
    if pick.is_some() {
        ui.close_menu();
    }
    pick
}

/// A centered dialog over a dimmed window. Returns true when the user clicks
/// outside it or presses Esc.
fn modal(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut Ui)) -> bool {
    let screen = ctx.screen_rect();
    let mut close = false;
    egui::Area::new(egui::Id::new((id, "dim"))).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
        let resp = ui.allocate_rect(screen, Sense::click());
        ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(175));
        close |= resp.clicked();
    });
    egui::Area::new(egui::Id::new(id)).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
        egui::Frame::none().fill(Color32::from_rgb(22, 23, 29)).stroke(Stroke::new(1.0_f32, BORDER)).rounding(16.0).inner_margin(egui::Margin::same(22.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 10.0), blur: 40.0, spread: 0.0, color: Color32::from_black_alpha(140) }).show(ui, |ui| {
            ui.set_width(width);
            add(ui);
        });
    });
    close |= ctx.input(|i| i.key_pressed(egui::Key::Escape));
    close
}

fn hotkey_text(h: &Hotkey) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if h.ctrl {
        parts.push("Ctrl");
    }
    if h.alt {
        parts.push(if cfg!(target_os = "macos") { "Option" } else { "Alt" });
    }
    if h.shift {
        parts.push("Shift");
    }
    parts.push(&h.key);
    parts.join(" + ")
}

/// Name used in the config file for a pressed key, if we support it.
fn key_name(k: egui::Key) -> Option<String> {
    use egui::Key as K;
    const DIGITS: [(K, &str); 10] =
        [(K::Num0, "0"), (K::Num1, "1"), (K::Num2, "2"), (K::Num3, "3"), (K::Num4, "4"), (K::Num5, "5"), (K::Num6, "6"), (K::Num7, "7"), (K::Num8, "8"), (K::Num9, "9")];
    const NAMED: [(K, &str); 10] = [
        (K::Insert, "Insert"),
        (K::Delete, "Delete"),
        (K::Home, "Home"),
        (K::End, "End"),
        (K::PageUp, "PageUp"),
        (K::PageDown, "PageDown"),
        (K::ArrowLeft, "Left"),
        (K::ArrowUp, "Up"),
        (K::ArrowRight, "Right"),
        (K::ArrowDown, "Down"),
    ];
    if let Some((_, n)) = DIGITS.iter().chain(NAMED.iter()).find(|(key, _)| *key == k) {
        return Some((*n).to_string());
    }
    let n = k.name();
    let is_letter = n.len() == 1 && n.chars().all(|c| c.is_ascii_uppercase());
    let is_f = n.starts_with('F') && n[1..].parse::<u32>().map(|i| (1..=12).contains(&i)).unwrap_or(false);
    (is_letter || is_f).then(|| n.to_string())
}

enum Captured {
    Cancel,
    Keys(Hotkey),
}

/// The next key press while listening. Esc cancels.
fn capture_hotkey(ctx: &egui::Context) -> Option<Captured> {
    ctx.input(|i| {
        for e in &i.events {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
                if *key == egui::Key::Escape {
                    return Some(Captured::Cancel);
                }
                if let Some(name) = key_name(*key) {
                    return Some(Captured::Keys(Hotkey { ctrl: modifiers.ctrl, alt: modifiers.alt, shift: modifiers.shift, key: name }));
                }
            }
        }
        None
    })
}

/// A shortcut row. Click the button, then press the new shortcut.
fn hotkey_row(ui: &mut Ui, title: &str, sub: &str, h: &mut Hotkey, listening: &mut Option<String>, changed: &mut bool) {
    let mine = listening.as_deref() == Some(title);
    row(ui, title, sub, |ui| {
        let text = if mine { "Press keys...".to_string() } else { hotkey_text(h) };
        let b = egui::Button::new(RichText::new(text).font(bold(14.0)).color(if mine { ACCENT } else { TEXT }))
            .fill(INPUT)
            .stroke(Stroke::new(if mine { 2.0_f32 } else { 1.0_f32 }, if mine { ACCENT } else { BORDER }))
            .rounding(8.0)
            .min_size(vec2(210.0, 34.0));
        if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click, then press the new shortcut").clicked() {
            if mine {
                *listening = None;
                sys::notify(sys::MSG_RESUME_KEYS);
            } else {
                if listening.is_none() {
                    // Release the global shortcuts, otherwise the overlay
                    // would swallow the combination before this window sees it.
                    sys::notify(sys::MSG_PAUSE_KEYS);
                }
                *listening = Some(title.to_string());
            }
        }
        if mine {
            match capture_hotkey(ui.ctx()) {
                Some(Captured::Keys(new)) => {
                    *h = new;
                    *changed = true;
                    *listening = None;
                    sys::notify(sys::MSG_RESUME_KEYS);
                }
                Some(Captured::Cancel) => {
                    *listening = None;
                    sys::notify(sys::MSG_RESUME_KEYS);
                }
                None => {}
            }
        }
    });
}

// ---------------------------------------------------------------------- style

fn setup_style(ctx: &egui::Context) {
    // Pinpoint is always dark, also when the system is set to light.
    ctx.set_theme(egui::Theme::Dark);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(egui::SystemTheme::Dark));

    let mut fonts = egui::FontDefinitions::default();
    // Has the arrows that some system fonts miss.
    fonts.families.entry(FontFamily::Proportional).or_default().push("Hack".into());
    let mut bold_fonts = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // The first pair that is installed; otherwise egui's own font.
    let read = |path: &str| std::fs::read(path).ok().map(egui::FontData::from_owned);
    if let Some((regular, strong)) = sys::FONTS.iter().find_map(|(r, b)| Some((read(r)?, read(b)))) {
        fonts.font_data.insert("system".into(), regular);
        if let Some(f) = fonts.families.get_mut(&FontFamily::Proportional) {
            f.insert(0, "system".into());
        }
        let name = if strong.is_some() { "system-bold" } else { "system" };
        bold_fonts.insert(0, name.into());
        if let Some(data) = strong {
            fonts.font_data.insert(name.into(), data);
        }
    }
    fonts.families.insert(bold_family(), bold_fonts);
    ctx.set_fonts(fonts);

    let mut s = (*ctx.style()).clone();
    s.text_styles.insert(TextStyle::Body, FontId::proportional(14.5));
    s.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
    s.text_styles.insert(TextStyle::Heading, FontId::new(22.0, bold_family()));
    s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
    s.spacing.item_spacing = vec2(10.0, 8.0);
    s.spacing.button_padding = vec2(14.0, 5.0);
    s.spacing.interact_size.y = 30.0;
    s.spacing.combo_width = 160.0;
    s.spacing.menu_margin = egui::Margin::same(8.0);

    let v = &mut s.visuals;
    v.dark_mode = true;
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = Color32::from_rgb(26, 27, 34);
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_rounding = egui::Rounding::same(12.0);
    v.menu_rounding = egui::Rounding::same(10.0);
    v.extreme_bg_color = INPUT;
    v.faint_bg_color = CARD;
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = Color32::from_rgb(30, 120, 92);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.slider_trailing_fill = true;
    let r = egui::Rounding::same(8.0);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.rounding = r;
    for (w, fill, stroke) in [
        (&mut v.widgets.inactive, Color32::from_rgb(33, 35, 44), BORDER),
        (&mut v.widgets.hovered, Color32::from_rgb(42, 45, 56), Color32::from_rgb(66, 70, 86)),
        (&mut v.widgets.active, Color32::from_rgb(50, 54, 68), ACCENT),
    ] {
        w.weak_bg_fill = fill;
        w.bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, stroke);
        w.rounding = r;
        w.fg_stroke = Stroke::new(1.0_f32, TEXT);
    }
    v.widgets.open.weak_bg_fill = Color32::from_rgb(42, 45, 56);
    v.widgets.open.rounding = r;
    ctx.set_style_of(egui::Theme::Dark, s);
}

impl eframe::App for App {
    /// Closing the window right after a change must not lose that change.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty_since.is_some() {
            self.commit();
        }
        if self.listening.is_some() || self.rec.is_some() {
            sys::notify(sys::MSG_RESUME_KEYS);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(ctx);
    }
}

impl App {
    fn show(&mut self, ctx: &egui::Context) {
        self.poll_external();
        self.poll_update();
        self.poll_install(ctx);
        let mut changed = false;

        // Undo/redo first, so the change detection below sees the result.
        let typing = ctx.memory(|m| m.focused().is_some());
        if !typing && self.listening.is_none() && self.rec.is_none() {
            let (undo, redo) = ctx.input_mut(|i| {
                let z = i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z));
                let y = i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y))
                    || i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z));
                (z, y)
            });
            if undo {
                self.pending_history = Some(History::Undo);
            } else if redo {
                self.pending_history = Some(History::Redo);
            }
        }
        if let Some(h) = self.pending_history.take() {
            if self.apply_history(h) {
                changed = true;
                self.toast(match h {
                    History::Undo => "Undone",
                    History::Redo => "Redone",
                });
            }
        }
        let before = self.snapshot();
        let (pressed, pressing) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.any_down() || i.pointer.any_released()));
        self.press += pressed as u64;
        self.pressing = pressing;

        if self.page == Page::Editor {
            // The editor uses the whole window.
            self.editor_page(ctx, &mut changed);
        } else {
            egui::SidePanel::left("side")
                .exact_width(236.0)
                .resizable(false)
                .frame(egui::Frame::none().fill(SIDE).stroke(Stroke::new(1.0_f32, BORDER)).inner_margin(egui::Margin::symmetric(14.0, 16.0)))
                .show(ctx, |ui| self.sidebar(ui, &mut changed));

            egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::symmetric(26.0, 18.0))).show(ctx, |ui| {
                self.banners(ui);
                match self.page {
                    Page::Explorer => self.explorer_page(ui, &mut changed),
                    Page::Loadouts => self.loadouts_page(ui, &mut changed),
                    Page::Settings => self.settings_page(ui, &mut changed),
                    _ => self.crosshair_page(ui, &mut changed),
                }
            });
        }

        match self.modal {
            Modal::Gallery => self.gallery(ctx, &mut changed),
            Modal::Welcome => self.welcome(ctx, &mut changed),
            Modal::Shortcuts => self.shortcuts_modal(ctx, &mut changed),
            Modal::News => self.news(ctx, &mut changed),
            Modal::None => {}
        }
        self.recorder(ctx, &mut changed);

        if let Some((text, at)) = &self.toast {
            if at.elapsed() < Duration::from_millis(2600) {
                egui::Area::new(egui::Id::new("toast")).order(egui::Order::Tooltip).anchor(Align2::CENTER_BOTTOM, vec2(118.0, -22.0)).interactable(false).show(ctx, |ui| {
                    egui::Frame::none().fill(Color32::from_rgb(36, 39, 48)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(60, 64, 78))).rounding(10.0).inner_margin(egui::Margin::symmetric(14.0, 8.0)).show(ui, |ui| {
                        ui.label(RichText::new(text.as_str()).color(TEXT));
                    });
                });
                ctx.request_repaint_after(Duration::from_millis(300));
            } else {
                self.toast = None;
            }
        }

        self.record(before);
        self.flush(changed, ctx);
        ctx.request_repaint_after(Duration::from_millis(700));
    }
}

pub fn run() {
    // After a 1.x update the old window needs a moment to exit.
    if let Some(ms) = arg("--delay").and_then(|s| s.parse::<u64>().ok()) {
        std::thread::sleep(Duration::from_millis(ms.min(5000)));
    }
    if let Ok(exe) = std::env::current_exe() {
        update::clean_up(&exe);
    }
    if !sys::claim_settings_window() {
        sys::focus_settings();
        return;
    }
    let icon = {
        let pm = render::logo(64);
        let rgba: Vec<u8> = pm.pixels().iter().flat_map(|p| {
            let d = p.demultiply();
            [d.red(), d.green(), d.blue(), d.alpha()]
        }).collect();
        egui::IconData { rgba, width: 64, height: 64 }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(APP_NAME).with_app_id("pinpoint").with_icon(icon).with_inner_size([1160.0, 780.0]).with_min_inner_size([980.0, 680.0]),
        renderer: eframe::Renderer::Glow,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };
    let _ = eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            setup_style(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            sys::on_focus_request(move || {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx.request_repaint();
            });
            Ok(Box::new(App::new(&cc.egui_ctx)))
        }),
    );
}
