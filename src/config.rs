use crate::art::{self, pt, Contour, Join, Layer, Style};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tiny_skia::Transform;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Profile {
    /// Stays the same for as long as the crosshair is in the list, so a
    /// loadout can point at it. 0 = none given yet.
    #[serde(skip_serializing_if = "is_zero")]
    pub id: u32,
    pub name: String,

    pub cross: bool,
    pub cross_len: u32,
    pub cross_thick: u32,
    pub cross_gap: u32,
    pub t_style: bool,
    pub rotation: f32,
    /// Use a different length for the vertical lines.
    pub cross_split: bool,
    pub cross_len_v: u32,

    pub dot: bool,
    pub dot_size: u32,
    pub dot_round: bool,
    /// Give the dot its own color instead of the main one.
    pub dot_own_color: bool,
    pub dot_color: [u8; 4],

    pub circle: bool,
    pub circle_radius: u32,
    pub circle_thick: u32,

    pub square: bool,
    /// Side length in pixels.
    pub square_size: u32,
    pub square_thick: u32,
    pub square_filled: bool,
    /// 45 turns the square into a diamond.
    pub square_rotation: f32,

    /// Four rounded corner brackets around the center.
    pub brackets: bool,
    /// Side length of the area the brackets frame.
    pub brackets_size: u32,
    /// Length of each bracket arm.
    pub brackets_arm: u32,
    pub brackets_thick: u32,
    pub brackets_radius: u32,
    pub brackets_rotation: f32,

    /// A "^" below the center.
    pub chevron: bool,
    pub chevron_size: u32,
    pub chevron_thick: u32,
    pub chevron_offset: u32,
    /// Put it above the center as a "v".
    pub chevron_flip: bool,

    pub use_image: bool,
    pub image_path: String,
    pub image_scale: f32,

    pub color: [u8; 4],
    pub opacity: f32,
    pub outline: bool,
    pub outline_thick: u32,
    pub outline_color: [u8; 4],

    /// A soft light around the whole crosshair, for a neon look.
    pub glow: bool,
    pub glow_size: f32,
    /// 1 is normal, higher is brighter.
    pub glow_strength: f32,
    /// Glow in one fixed color instead of the color of each part.
    pub glow_own_color: bool,
    pub glow_color: [u8; 4],

    /// Become see-through while a button is held.
    pub fade: bool,
    /// How much of it is left then, 0 to 1.
    pub fade_to: f32,
    pub fade_key: Hotkey,
    /// Press once to fade and again to come back, instead of holding.
    pub fade_switch: bool,

    /// Draw `layers` (made in the editor) instead of the parts above.
    pub custom: bool,
    #[serde(with = "art::compact", skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,

    /// 0 = primary monitor, otherwise index in the monitor list.
    pub monitor: u32,
    /// Offset in pixels from the centre of the monitor.
    pub offset_x: i32,
    pub offset_y: i32,

    /// Executable names (e.g. `cs2.exe`) that activate this profile.
    pub games: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: 0,
            name: "New profile".into(),
            cross: true,
            cross_len: 6,
            cross_thick: 2,
            cross_gap: 4,
            t_style: false,
            rotation: 0.0,
            cross_split: false,
            cross_len_v: 6,
            dot: false,
            dot_size: 2,
            dot_round: false,
            dot_own_color: false,
            dot_color: [255, 64, 64, 255],
            circle: false,
            circle_radius: 12,
            circle_thick: 2,
            square: false,
            square_size: 16,
            square_thick: 2,
            square_filled: false,
            square_rotation: 0.0,
            brackets: false,
            brackets_size: 28,
            brackets_arm: 9,
            brackets_thick: 2,
            brackets_radius: 6,
            brackets_rotation: 0.0,
            chevron: false,
            chevron_size: 9,
            chevron_thick: 2,
            chevron_offset: 10,
            chevron_flip: false,
            use_image: false,
            image_path: String::new(),
            image_scale: 1.0,
            color: [0, 255, 102, 255],
            opacity: 1.0,
            outline: true,
            outline_thick: 1,
            outline_color: [0, 0, 0, 255],
            glow: false,
            glow_size: 6.0,
            glow_strength: 1.5,
            glow_own_color: false,
            glow_color: [0, 229, 255, 255],
            fade: true,
            fade_to: 0.3,
            fade_key: Hotkey::just("Mouse2"),
            fade_switch: false,
            custom: false,
            layers: Vec::new(),
            monitor: 0,
            offset_x: 0,
            offset_y: 0,
            games: Vec::new(),
        }
    }
}

impl Profile {
    /// Does it look the same? The name counts, the games do not.
    fn same(&self, other: &Profile) -> bool {
        let bare = |p: &Profile| Profile { id: 0, games: Vec::new(), ..p.clone() };
        bare(self) == bare(other)
    }

    pub fn sanitize(&mut self) {
        self.cross_len = self.cross_len.min(200);
        self.cross_thick = self.cross_thick.clamp(1, 40);
        self.cross_gap = self.cross_gap.min(100);
        self.dot_size = self.dot_size.clamp(1, 60);
        self.circle_radius = self.circle_radius.clamp(1, 300);
        self.circle_thick = self.circle_thick.clamp(1, 40);
        self.square_size = self.square_size.clamp(2, 200);
        self.square_thick = self.square_thick.clamp(1, 40);
        self.square_rotation = self.square_rotation.clamp(-180.0, 180.0);
        self.cross_len_v = self.cross_len_v.min(200);
        self.brackets_size = self.brackets_size.clamp(4, 300);
        self.brackets_arm = self.brackets_arm.clamp(1, 150);
        self.brackets_thick = self.brackets_thick.clamp(1, 20);
        self.brackets_radius = self.brackets_radius.min(60);
        self.brackets_rotation = self.brackets_rotation.clamp(-180.0, 180.0);
        self.chevron_size = self.chevron_size.clamp(2, 60);
        self.chevron_thick = self.chevron_thick.clamp(1, 20);
        self.chevron_offset = self.chevron_offset.min(200);
        self.outline_thick = self.outline_thick.min(10);
        self.opacity = self.opacity.clamp(0.05, 1.0);
        self.image_scale = self.image_scale.clamp(0.1, 8.0);
        self.rotation = self.rotation.clamp(-180.0, 180.0);
        self.offset_x = self.offset_x.clamp(-8000, 8000);
        self.offset_y = self.offset_y.clamp(-8000, 8000);
        let safe = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        self.glow_size = safe(self.glow_size, 0.5, 40.0);
        self.glow_strength = safe(self.glow_strength, 0.1, 5.0);
        self.fade_to = safe(self.fade_to, 0.0, 1.0);
        self.fade_key.check();
        art::sanitize(&mut self.layers);
        self.games.retain(|g| !g.trim().is_empty());
    }

    /// What gets drawn: the layers from the editor, or the parts of the Shape
    /// tab as layers. This is also what the editor starts from.
    pub fn drawing(&self) -> Vec<Layer> {
        if self.custom {
            self.layers.clone()
        } else if self.use_image {
            Vec::new()
        } else {
            self.parts()
        }
    }

    fn parts(&self) -> Vec<Layer> {
        let mut v = Vec::new();
        let o = pt(0.0, 0.0);
        // Straight edges that sit on whole pixels must stay perfectly sharp.
        let turned = |mut l: Layer, deg: f32| {
            if deg == 0.0 {
                l.crisp = true;
            } else {
                l.transform(Transform::from_rotate(deg));
            }
            l
        };
        let look = Layer { color: self.color, fill_color: self.color, ..Layer::default() };
        if self.cross {
            // An odd thickness covers the pixel right of and below the exact
            // middle, so the lines there start one pixel later.
            let odd = (self.cross_thick % 2) as f32;
            let (m, gap) = (odd / 2.0, self.cross_gap as f32);
            let len = self.cross_len as f32;
            let len_v = if self.cross_split { self.cross_len_v as f32 } else { len };
            let mut lines = vec![
                ("Right line", len, pt(odd + gap, m), pt(odd + gap + len, m)),
                ("Left line", len, pt(-gap, m), pt(-gap - len, m)),
                ("Bottom line", len_v, pt(m, odd + gap), pt(m, odd + gap + len_v)),
            ];
            if !self.t_style {
                lines.push(("Top line", len_v, pt(m, -gap), pt(m, -gap - len_v)));
            }
            for (k, (name, len, a, b)) in lines.into_iter().enumerate() {
                if len > 0.0 {
                    // They belong together, each turned its own way.
                    let turn = [0.0, 180.0, 90.0, 270.0][k];
                    v.push(turned(Layer { width: self.cross_thick as f32, link: 1, turn, ..look.with_path(name, vec![Contour::line(a, b)]) }, self.rotation));
                }
            }
        }
        if self.square {
            let (s, t) = (self.square_size as f32, self.square_thick as f32);
            let a = -((self.square_size / 2) as f32);
            let solid = self.square_filled || t * 2.0 >= s;
            let inset = if solid { 0.0 } else { t / 2.0 };
            let path = vec![Contour::rect(pt(a + inset, a + inset), pt(a + s - inset, a + s - inset))];
            let style = if solid { Style::Fill } else { Style::Line };
            v.push(turned(Layer { style, width: t, ..look.with_path("Square", path) }, self.square_rotation));
        }
        if self.circle {
            v.push(Layer { width: self.circle_thick as f32, ..look.with_path("Circle", vec![Contour::circle(self.circle_radius as f32)]) });
        }
        if self.brackets {
            let (h, arm) = (self.brackets_size as f32 / 2.0, self.brackets_arm as f32);
            let path = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y): (f32, f32)| Contour::poly(&[pt(x * h, y * (h - arm)), pt(x * h, y * h), pt(x * (h - arm), y * h)], false))
                .to_vec();
            let mut l = Layer { width: self.brackets_thick as f32, radius: (self.brackets_radius as f32).min(h), join: Join::Round, ..look.with_path("Corners", path) };
            l.transform(Transform::from_rotate(self.brackets_rotation));
            v.push(l);
        }
        if self.chevron {
            let (s, d) = (self.chevron_size as f32, self.chevron_offset as f32);
            let y = if self.chevron_flip { -1.0 } else { 1.0 };
            let path = vec![Contour::poly(&[pt(-s, y * (d + s)), pt(0.0, y * d), pt(s, y * (d + s))], false)];
            v.push(Layer { width: self.chevron_thick as f32, join: Join::Round, ..look.with_path("Arrow", path) });
        }
        if self.dot {
            let s = self.dot_size as f32;
            let color = if self.dot_own_color { self.dot_color } else { self.color };
            let lo = -((self.dot_size / 2) as f32);
            let path = if self.dot_round { Contour::ellipse(o, s / 2.0, s / 2.0) } else { Contour::rect(pt(lo, lo), pt(lo + s, lo + s)) };
            v.push(Layer { style: Style::Fill, color, crisp: !self.dot_round, ..look.with_path("Dot", vec![path]) });
        }
        v
    }

    /// Gives everything one color, whatever it is made of.
    pub fn recolor(&mut self, c: [u8; 3]) {
        let set = |x: &mut [u8; 4]| *x = [c[0], c[1], c[2], x[3]];
        set(&mut self.color);
        set(&mut self.glow_color);
        self.dot_own_color = false;
        self.layers.iter_mut().filter(|l| !l.erase).for_each(|l| tint(l, c));
    }
}

/// Gives one part a color.
pub fn tint(l: &mut Layer, c: [u8; 3]) {
    let set = |x: &mut [u8; 4]| *x = [c[0], c[1], c[2], x[3]];
    set(&mut l.color);
    set(&mut l.fill_color);
    match l.gradient {
        art::Gradient::Rainbow => l.gradient = art::Gradient::None,
        _ => l.color2 = art::shift_hue(l.color, 50.0),
    }
}

pub fn presets() -> Vec<Profile> {
    let b = Profile::default();
    let white = [255, 255, 255, 255];
    vec![
        Profile { name: "Classic".into(), ..b.clone() },
        Profile { name: "Dot".into(), cross: false, dot: true, dot_size: 4, dot_round: true, ..b.clone() },
        Profile { name: "Tiny cross".into(), cross_len: 3, cross_thick: 1, cross_gap: 2, color: white, ..b.clone() },
        Profile { name: "T-style".into(), t_style: true, cross_len: 8, cross_gap: 3, color: [0, 229, 255, 255], ..b.clone() },
        Profile { name: "Ring".into(), cross: false, dot: true, dot_size: 2, circle: true, circle_radius: 14, color: [255, 214, 0, 255], ..b.clone() },
        Profile { name: "Square".into(), cross: false, dot: true, dot_size: 2, square: true, square_size: 14, color: [255, 64, 64, 255], ..b.clone() },
        Profile { name: "X cross".into(), rotation: 45.0, cross_len: 7, cross_gap: 3, color: [255, 64, 64, 255], ..b.clone() },
        Profile {
            name: "Brackets".into(),
            cross: false,
            dot: true,
            dot_size: 3,
            brackets: true,
            brackets_size: 30,
            brackets_arm: 9,
            brackets_radius: 7,
            color: white,
            ..b.clone()
        },
        Profile {
            name: "Frame".into(),
            cross: false,
            dot: true,
            dot_size: 2,
            dot_round: true,
            brackets: true,
            brackets_size: 44,
            brackets_arm: 12,
            brackets_thick: 3,
            brackets_radius: 0,
            color: [0, 255, 102, 255],
            ..b.clone()
        },
        Profile { name: "Plus".into(), cross_len: 10, cross_thick: 1, cross_gap: 0, color: white, ..b.clone() },
        Profile { name: "Precision".into(), cross_len: 20, cross_thick: 1, cross_gap: 8, dot: true, dot_size: 2, color: [255, 64, 64, 255], ..b.clone() },
        Profile { name: "Thick cross".into(), cross_len: 12, cross_thick: 4, cross_gap: 5, color: white, ..b.clone() },
        Profile { name: "Tall cross".into(), cross_split: true, cross_len: 4, cross_len_v: 10, cross_gap: 3, color: [0, 229, 255, 255], ..b.clone() },
        Profile { name: "Hollow ring".into(), cross: false, circle: true, circle_radius: 8, circle_thick: 2, color: white, ..b.clone() },
        Profile { name: "Big circle".into(), cross: false, dot: true, dot_size: 2, circle: true, circle_radius: 26, circle_thick: 1, color: [0, 255, 102, 255], ..b.clone() },
        Profile {
            name: "Diamond".into(),
            cross: false,
            dot: true,
            dot_size: 2,
            square: true,
            square_size: 16,
            square_rotation: 45.0,
            color: [255, 0, 200, 255],
            ..b.clone()
        },
        Profile { name: "Pixel".into(), cross: false, square: true, square_size: 4, square_filled: true, color: white, ..b.clone() },
        Profile {
            name: "Chevron".into(),
            cross: false,
            dot: true,
            dot_size: 2,
            chevron: true,
            chevron_size: 8,
            chevron_offset: 8,
            color: [255, 214, 0, 255],
            ..b.clone()
        },
        Profile {
            name: "Sniper".into(),
            cross_len: 40,
            cross_thick: 1,
            cross_gap: 6,
            dot: true,
            dot_size: 2,
            circle: true,
            circle_radius: 60,
            circle_thick: 1,
            color: [255, 64, 64, 200],
            ..b
        },
    ]
}
/// The few profiles a fresh install starts with. The rest are in the
/// "new profile" menu.
pub fn default_profiles() -> Vec<Profile> {
    const NAMES: [&str; 5] = ["Classic", "Dot", "Brackets", "T-style", "Ring"];
    presets().into_iter().filter(|p| NAMES.contains(&p.name.as_str())).collect()
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl Hotkey {
    fn ca(key: &str) -> Self {
        Self { ctrl: true, alt: true, shift: false, key: key.into() }
    }

    /// One key or mouse button on its own.
    pub fn just(key: &str) -> Self {
        Self { ctrl: false, alt: false, shift: false, key: key.into() }
    }

    /// Nothing recorded yet.
    pub fn none() -> Self {
        Self::just("")
    }

    pub fn is_set(&self) -> bool {
        !self.key.is_empty()
    }

    pub fn modifiers(&self) -> u32 {
        self.ctrl as u32 + self.alt as u32 + self.shift as u32
    }

    /// Is it pressed? Other keys may be down too: aiming while running with
    /// Shift is still aiming.
    pub fn held(&self, down: &dyn Fn(&str) -> bool) -> bool {
        self.is_set() && (!self.ctrl || down("Ctrl")) && (!self.alt || down("Alt")) && (!self.shift || down("Shift")) && down(&self.key)
    }

    /// Forgets a key that does not exist, for example from someone's code.
    fn check(&mut self) {
        if !button_names().contains(&self.key) {
            *self = Self::none();
        }
    }
}

impl Default for Hotkey {
    fn default() -> Self {
        Self::ca("F1")
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Hotkeys {
    pub toggle: Hotkey,
    pub next: Hotkey,
    pub drag: Hotkey,
    pub settings: Hotkey,
}

impl Default for Hotkeys {
    fn default() -> Self {
        // Linux uses Ctrl + Alt + F1 itself to switch screens, and the F keys
        // of a Mac change the sound and brightness.
        let key = |f, digit| Hotkey::ca(if cfg!(windows) { f } else { digit });
        Self { toggle: key("F1", "1"), next: key("F2", "2"), drag: key("F3", "3"), settings: key("F4", "4") }
    }
}

/// One button of a loadout and the crosshair it shows.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Slot {
    /// `Profile::id`, or 0 when there is none (any more).
    pub crosshair: u32,
    pub key: Hotkey,
}

impl Default for Slot {
    fn default() -> Self {
        Self { crosshair: 0, key: Hotkey::none() }
    }
}

/// A set of buttons that each show their own crosshair, usually for one game.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Loadout {
    pub name: String,
    /// Use it in every program. At most one loadout has this.
    pub everywhere: bool,
    /// Programs that turn this loadout on by themselves.
    pub games: Vec<String>,
    pub slots: Vec<Slot>,
}

pub const MAX_LOADOUTS: usize = 50;
pub const MAX_SLOTS: usize = 40;

impl Loadout {
    fn sanitize(&mut self) {
        self.name = self.name.chars().take(60).collect();
        self.games.retain(|g| !g.trim().is_empty());
        self.slots.truncate(MAX_SLOTS);
        for s in &mut self.slots {
            s.key.check();
        }
    }
}

/// Raise this when there is something new to show in the "What's new" screen.
pub const NEWS: u32 = 3;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    /// Whether the crosshair is shown. Remembered across restarts.
    pub enabled: bool,
    pub active: usize,
    /// Switch profile automatically when a listed game is in the foreground.
    pub auto_switch: bool,
    /// Only show the crosshair while a listed game is in the foreground.
    pub hide_outside_games: bool,
    /// Re-assert "always on top" when the foreground window changes.
    pub keep_on_top: bool,
    /// Open the settings window when the exe is started by hand.
    /// Starting with Windows always stays in the tray.
    pub open_settings_on_start: bool,
    /// Ask GitHub whether a newer version exists when the settings open.
    pub check_updates: bool,
    /// The welcome card has been closed once.
    pub welcome_done: bool,
    /// The user has answered the "add shortcuts?" question once.
    pub shortcuts_asked: bool,
    /// The last "What's new" screen that was shown, see `NEWS`.
    pub news_seen: u32,
    /// Background colors offered under the preview. The user can add,
    /// change and remove them.
    pub preview_colors: Vec<[u8; 3]>,
    /// Which of `preview_colors` the preview uses.
    pub preview_color: usize,
    /// Use the half light, half dark background instead.
    pub preview_split: bool,
    /// Changing one part also changes the parts that belong with it.
    pub change_together: bool,
    /// See-through is on by default since 2.4.1. Without this in the file, the
    /// crosshairs are older and get it once.
    #[serde(default)]
    pub fade_given: bool,
    pub hotkeys: Hotkeys,
    pub profiles: Vec<Profile>,
    pub loadouts: Vec<Loadout>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            active: 0,
            auto_switch: true,
            hide_outside_games: false,
            keep_on_top: true,
            open_settings_on_start: true,
            check_updates: true,
            welcome_done: false,
            shortcuts_asked: false,
            news_seen: 0,
            preview_colors: default_preview_colors(),
            preview_color: 0,
            preview_split: false,
            change_together: false,
            fade_given: true,
            hotkeys: Hotkeys::default(),
            profiles: default_profiles(),
            loadouts: Vec::new(),
        }
    }
}

pub const MAX_PREVIEW_COLORS: usize = 12;

/// Dark, light, grass and sky.
pub fn default_preview_colors() -> Vec<[u8; 3]> {
    vec![[22, 24, 28], [214, 218, 224], [52, 92, 60], [96, 140, 184]]
}

fn appdata() -> PathBuf {
    if cfg!(windows) {
        return std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") {
        return home.join("Library/Application Support");
    }
    // A relative XDG path has to be ignored.
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    xdg.unwrap_or_else(|| home.join(".config"))
}

/// `%APPDATA%\Pinpoint`, `~/.config/pinpoint` on Linux, or
/// `~/Library/Application Support/Pinpoint` on macOS. The first time, profiles from the 1.x folder
/// (`%APPDATA%\Crosshair`) are copied over; the old folder is left alone.
pub fn dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let new = appdata().join(if cfg!(target_os = "linux") { "pinpoint" } else { "Pinpoint" });
        let old = appdata().join("Crosshair").join("config.toml");
        if !new.join("config.toml").exists() && old.exists() && std::fs::create_dir_all(&new).is_ok() {
            let _ = std::fs::copy(&old, new.join("config.toml"));
        }
        new
    })
    .clone()
}

pub fn path() -> PathBuf {
    dir().join("config.toml")
}

impl Config {
    pub fn load() -> Self {
        let mut cfg = match std::fs::read_to_string(path()) {
            Ok(text) => toml::from_str::<Config>(&text).unwrap_or_else(|_| {
                // Hand-edited file that no longer parses: keep a copy so the
                // next save does not silently destroy the user's profiles.
                let _ = std::fs::copy(path(), dir().join("config.toml.bak"));
                Config::default()
            }),
            Err(_) => Config::default(),
        };
        cfg.give_fade();
        cfg.sanitize();
        cfg
    }

    /// Turns see-through on for crosshairs from before it was the default.
    /// Only once, so turning it off stays off.
    fn give_fade(&mut self) {
        if std::mem::replace(&mut self.fade_given, true) {
            return;
        }
        for p in &mut self.profiles {
            p.fade = true;
            if !p.fade_key.is_set() {
                p.fade_key = Hotkey::just("Mouse2");
            }
        }
    }

    pub fn sanitize(&mut self) {
        if self.profiles.is_empty() {
            self.profiles = default_profiles();
        }
        if self.preview_colors.is_empty() {
            self.preview_colors = default_preview_colors();
        }
        self.preview_colors.truncate(MAX_PREVIEW_COLORS);
        self.preview_color = self.preview_color.min(self.preview_colors.len() - 1);
        for p in &mut self.profiles {
            p.sanitize();
        }
        self.active = self.active.min(self.profiles.len() - 1);
        self.give_ids();
        self.loadouts.truncate(MAX_LOADOUTS);
        let mut taken = false;
        for l in &mut self.loadouts {
            l.sanitize();
            for s in &mut l.slots {
                if !self.profiles.iter().any(|p| p.id == s.crosshair) {
                    s.crosshair = 0;
                }
            }
            l.everywhere &= !taken;
            taken |= l.everywhere;
        }
    }

    /// Every crosshair gets its own number. A copy gets a new one.
    pub fn give_ids(&mut self) {
        let mut next = self.profiles.iter().map(|p| p.id).max().unwrap_or(0);
        let mut seen = std::collections::HashSet::from([0]);
        for p in &mut self.profiles {
            if !seen.insert(p.id) {
                next = next.wrapping_add(1);
                while !seen.insert(next) {
                    next = next.wrapping_add(1);
                }
                p.id = next;
            }
        }
    }

    /// Adds crosshairs and loadouts from somewhere else. With `reuse`, a
    /// crosshair that is already in the list is not added again.
    pub fn adopt(&mut self, set: Shared, reuse: bool) {
        self.give_ids();
        let mut new_id = std::collections::HashMap::new();
        for mut p in set.profiles {
            let old = p.id;
            let known = self.profiles.iter().find(|q| reuse && q.same(&p)).map(|q| q.id);
            let id = known.unwrap_or_else(|| {
                p.id = 0;
                self.profiles.push(p);
                self.give_ids();
                self.profiles[self.profiles.len() - 1].id
            });
            if old != 0 {
                new_id.entry(old).or_insert(id);
            }
        }
        for mut l in set.loadouts {
            for s in &mut l.slots {
                s.crosshair = new_id.get(&s.crosshair).copied().unwrap_or(0);
            }
            // Works right away, unless another loadout is already on.
            l.everywhere = !self.loadouts.iter().any(|l| l.everywhere);
            self.loadouts.push(l);
        }
        self.sanitize();
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(dir())?;
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = dir().join("config.toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path())
    }

    pub fn mtime() -> Option<std::time::SystemTime> {
        std::fs::metadata(path()).and_then(|m| m.modified()).ok()
    }

    /// Index of the first profile that lists this executable. The same game is
    /// `cs2` on Linux and `cs2.exe` on Windows, so `.exe` does not count.
    pub fn game_profile(&self, exe: &str) -> Option<usize> {
        self.profiles.iter().position(|p| lists(&p.games, exe))
    }

    /// The same for loadouts.
    pub fn game_loadout(&self, exe: &str) -> Option<usize> {
        self.loadouts.iter().position(|l| lists(&l.games, exe))
    }

    pub fn has_games(&self) -> bool {
        self.profiles.iter().any(|p| !p.games.is_empty()) || self.loadouts.iter().any(|l| !l.games.is_empty())
    }
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn lists(games: &[String], exe: &str) -> bool {
    fn bare(n: &str) -> String {
        let n = n.trim().to_ascii_lowercase();
        n.strip_suffix(".exe").unwrap_or(&n).to_string()
    }
    let exe = bare(exe);
    games.iter().any(|g| bare(g) == exe)
}

pub fn key_names() -> Vec<String> {
    let mut v: Vec<String> = (1..=12).map(|i| format!("F{i}")).collect();
    v.extend((b'A'..=b'Z').map(|c| (c as char).to_string()));
    v.extend((b'0'..=b'9').map(|c| (c as char).to_string()));
    v.extend(["Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Left", "Up", "Right", "Down"].map(String::from));
    v
}

/// Everything that can be recorded for a loadout or the see-through button.
/// These are only looked at, so unlike a global shortcut they may be plain
/// keys and mouse buttons.
pub fn button_names() -> Vec<String> {
    let mut v = key_names();
    v.extend(["Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5", "Shift", "Ctrl", "Alt", "Space", "Tab", "Enter", "Backspace"].map(String::from));
    v.extend(",./;'[]\\`-=".chars().map(String::from));
    v
}

/// Windows key code.
pub fn vk(name: &str) -> Option<u32> {
    match name {
        "Insert" => Some(0x2D),
        "Delete" => Some(0x2E),
        "Home" => Some(0x24),
        "End" => Some(0x23),
        "PageUp" => Some(0x21),
        "PageDown" => Some(0x22),
        "Left" => Some(0x25),
        "Up" => Some(0x26),
        "Right" => Some(0x27),
        "Down" => Some(0x28),
        n if n.len() >= 2 && n.starts_with('F') => {
            n[1..].parse::<u32>().ok().filter(|i| (1..=12).contains(i)).map(|i| 0x6F + i)
        }
        n if n.len() == 1 => {
            let c = n.as_bytes()[0].to_ascii_uppercase();
            (c.is_ascii_uppercase() || c.is_ascii_digit()).then_some(c as u32)
        }
        _ => None,
    }
}

const SHARE_PREFIX: &str = "XH1:";

pub fn export_code(p: &Profile) -> String {
    use base64::Engine;
    let mut q = p.clone();
    q.games.clear();
    let text = toml::to_string(&q).unwrap_or_default();
    format!("{SHARE_PREFIX}{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(text))
}

pub fn import_code(code: &str) -> Option<Profile> {
    use base64::Engine;
    let body = code.trim().strip_prefix(SHARE_PREFIX)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body).ok()?;
    let mut p: Profile = toml::from_str(std::str::from_utf8(&bytes).ok()?).ok()?;
    p.sanitize();
    Some(p)
}

/// A Pinpoint share code (`XH1:...`) or a Valorant crosshair code (`0;P;...`).
pub fn import_any(code: &str) -> Option<Profile> {
    let mut p = import_code(code).or_else(|| crate::valorant::import(code))?;
    p.sanitize();
    Some(p)
}

/// Crosshairs and the loadouts that use them.
#[derive(Default)]
pub struct Shared {
    pub profiles: Vec<Profile>,
    pub loadouts: Vec<Loadout>,
}

const LOADOUT_PREFIX: &str = "XL1:";

/// What is inside a loadout code.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct LoadoutCode {
    loadout: Loadout,
    /// Only what differs from a standard crosshair, to keep the code short.
    crosshairs: Vec<toml::Table>,
}

/// One code with the buttons, the games and every crosshair of a loadout.
pub fn export_loadout(l: &Loadout, profiles: &[Profile]) -> String {
    use base64::Engine;
    let plain = toml::Table::try_from(Profile::default()).unwrap_or_default();
    let crosshairs = profiles
        .iter()
        .filter(|p| p.id != 0 && l.slots.iter().any(|s| s.crosshair == p.id))
        .filter_map(|p| {
            // The place of a picture on this computer is nobody's business.
            let p = Profile { games: Vec::new(), image_path: String::new(), ..p.clone() };
            let mut t = toml::Table::try_from(p).ok()?;
            t.retain(|k, v| plain.get(k) != Some(v));
            Some(t)
        })
        .collect();
    let text = toml::to_string(&LoadoutCode { loadout: l.clone(), crosshairs }).unwrap_or_default();
    format!("{LOADOUT_PREFIX}{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(text))
}

pub fn import_loadout(code: &str) -> Option<Shared> {
    use base64::Engine;
    // Chat programs can break a long code into lines.
    let code: String = code.split_whitespace().collect();
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(code.strip_prefix(LOADOUT_PREFIX)?).ok()?;
    let c: LoadoutCode = toml::from_str(std::str::from_utf8(&bytes).ok()?).ok()?;
    let mut loadout = c.loadout;
    loadout.sanitize();
    let mut profiles = c.crosshairs.into_iter().take(MAX_SLOTS).map(|t| t.try_into::<Profile>().ok()).collect::<Option<Vec<_>>>()?;
    profiles.iter_mut().for_each(Profile::sanitize);
    Some(Shared { profiles, loadouts: vec![loadout] })
}

/// All profiles in one file, for "Save a backup" / "Load a backup".
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Backup {
    app: String,
    profiles: Vec<Profile>,
    loadouts: Vec<Loadout>,
}

pub fn backup_text(profiles: &[Profile], loadouts: &[Loadout]) -> String {
    let b = Backup { app: format!("Pinpoint {}", env!("CARGO_PKG_VERSION")), profiles: profiles.to_vec(), loadouts: loadouts.to_vec() };
    toml::to_string_pretty(&b).unwrap_or_default()
}

/// What is in a backup file. Also accepts a whole config.toml.
pub fn read_backup(text: &str) -> Option<Shared> {
    let b: Backup = toml::from_str(text).ok()?;
    let mut v = b.profiles;
    if v.is_empty() {
        return None;
    }
    for p in &mut v {
        p.sanitize();
    }
    let mut loadouts = b.loadouts;
    loadouts.iter_mut().for_each(Loadout::sanitize);
    Some(Shared { profiles: v, loadouts })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_crosshairs_get_see_through_once() {
        let mut c: Config = toml::from_str("[[profiles]]\nname = \"Old\"\nfade = false").unwrap();
        c.give_fade();
        assert!(c.profiles[0].fade && c.profiles[0].fade_key == Hotkey::just("Mouse2"));
        c.profiles[0].fade = false;
        let mut again: Config = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
        again.give_fade();
        assert!(!again.profiles[0].fade, "turned off stays off");
    }

    #[test]
    fn share_code_round_trip() {
        let mut p = presets()[3].clone();
        p.games.push("game.exe".into());
        let back = import_any(&export_code(&p)).unwrap();
        assert_eq!(back.name, p.name);
        assert_eq!(back.cross_len, p.cross_len);
        assert!(back.games.is_empty(), "share codes never carry the game list");
    }

    #[test]
    fn backup_round_trip() {
        let v = presets();
        let back = read_backup(&backup_text(&v, &[])).unwrap();
        assert_eq!(back.profiles.len(), v.len());
        assert_eq!(back.profiles[5], v[5]);
    }

    fn with_loadout() -> Config {
        let mut c = Config::default();
        c.profiles[1].games.push("secret.exe".into());
        c.profiles[1].image_path = "C:/Users/me/x.png".into();
        c.profiles[4].fade_to = 0.75;
        c.sanitize();
        let slots = vec![Slot { crosshair: c.profiles[4].id, key: Hotkey::just("1") }, Slot { crosshair: c.profiles[1].id, key: Hotkey::just("Mouse4") }];
        c.loadouts.push(Loadout { name: "Fortnite".into(), everywhere: true, games: vec!["fn.exe".into()], slots });
        c
    }

    /// The names of the crosshairs behind the buttons of a loadout.
    fn names(c: &Config, l: usize) -> Vec<&str> {
        c.loadouts[l].slots.iter().map(|s| c.profiles.iter().find(|p| p.id == s.crosshair).map(|p| p.name.as_str()).unwrap_or("-")).collect()
    }

    #[test]
    fn a_loadout_travels_with_its_crosshairs() {
        let c = with_loadout();
        let code = export_loadout(&c.loadouts[0], &c.profiles);
        assert!(code.len() < 1200, "short enough for a chat message: {}", code.len());
        let set = import_loadout(&format!(" {}\n{} ", &code[..50], &code[50..])).unwrap();
        assert!(set.profiles.iter().all(|p| p.games.is_empty() && p.image_path.is_empty()), "nothing private inside");

        // To someone with other crosshairs under the same numbers.
        let mut other = Config { profiles: presets()[8..12].to_vec(), ..Config::default() };
        other.sanitize();
        other.adopt(import_loadout(&code).unwrap(), true);
        assert_eq!((other.profiles.len(), names(&other, 0)), (6, vec!["Brackets", "Dot"]));
        assert!(other.loadouts[0].everywhere && other.profiles[4..].iter().any(|p| p.fade_to == 0.75));
        assert_eq!(other.loadouts[0].slots[1].key, Hotkey::just("Mouse4"));

        // A second time: the same crosshairs are used again.
        other.adopt(import_loadout(&code).unwrap(), true);
        assert_eq!((other.profiles.len(), names(&other, 1)), (6, vec!["Brackets", "Dot"]));
        assert!(!other.loadouts[1].everywhere, "only one can be on everywhere");
    }

    #[test]
    fn a_backup_keeps_the_loadouts() {
        let mut c = with_loadout();
        c.adopt(read_backup(&backup_text(&c.profiles, &c.loadouts)).unwrap(), false);
        assert_eq!((c.profiles.len(), c.loadouts.len()), (10, 2));
        assert_eq!(names(&c, 1), ["Brackets", "Dot"]);
        assert_ne!(c.loadouts[0].slots[0].crosshair, c.loadouts[1].slots[0].crosshair);
    }

    #[test]
    fn a_loadout_follows_its_crosshairs() {
        let mut c = with_loadout();
        c.profiles.swap(1, 4);
        let copy = c.profiles[1].clone();
        c.profiles.insert(0, copy);
        c.profiles[0].name = "Other".into();
        c.sanitize();
        // The copy that comes first keeps the number, so a copy has to go in
        // behind the original or without a number.
        assert_eq!(names(&c, 0), ["Other", "Dot"]);
        c.profiles.retain(|p| p.name != "Dot");
        c.sanitize();
        assert_eq!(names(&c, 0), ["Other", "-"]);
    }

    #[test]
    fn strange_loadout_codes() {
        assert!(import_loadout("XL1:!!!").is_none() && import_loadout("XH1:abc").is_none());
        let mut c = with_loadout();
        c.loadouts[0].slots[0].key = Hotkey::just("Nonsense");
        let set = import_loadout(&export_loadout(&c.loadouts[0], &c.profiles)).unwrap();
        assert!(!set.loadouts[0].slots[0].key.is_set());
    }

    #[test]
    fn saved_settings_come_back_the_same() {
        let c = with_loadout();
        let mut back: Config = toml::from_str(&toml::to_string_pretty(&c).unwrap()).unwrap();
        back.sanitize();
        assert_eq!(back, c);
    }

    #[test]
    fn old_config_still_loads() {
        let text = "enabled = true\nactive = 0\n[[profiles]]\nname = \"Old\"\ncross_len = 9\n";
        let mut c: Config = toml::from_str(text).unwrap();
        c.sanitize();
        assert_eq!(c.profiles[0].name, "Old");
        assert_eq!(c.profiles[0].cross_len, 9);
        assert!(c.check_updates);
        assert!(!c.profiles[0].dot_own_color);
    }

    #[test]
    fn garbage_is_rejected() {
        assert!(import_any("hello").is_none());
        assert!(import_any("XH1:!!!").is_none());
        assert!(read_backup("nope = 1").is_none());
    }
}
