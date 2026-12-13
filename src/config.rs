use crate::art::{self, pt, Contour, Join, Layer, Style};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tiny_skia::Transform;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Profile {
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
                ("Left line", len, pt(-gap - len, m), pt(-gap, m)),
                ("Bottom line", len_v, pt(m, odd + gap), pt(m, odd + gap + len_v)),
            ];
            if !self.t_style {
                lines.push(("Top line", len_v, pt(m, -gap - len_v), pt(m, -gap)));
            }
            for (name, len, a, b) in lines {
                if len > 0.0 {
                    v.push(turned(Layer { width: self.cross_thick as f32, ..look.with_path(name, vec![Contour::line(a, b)]) }, self.rotation));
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
        for l in self.layers.iter_mut().filter(|l| !l.erase) {
            set(&mut l.color);
            set(&mut l.fill_color);
            match l.gradient {
                art::Gradient::Rainbow => l.gradient = art::Gradient::None,
                _ => l.color2 = art::shift_hue(l.color, 50.0),
            }
        }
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
    /// Background colors offered under the preview. The user can add,
    /// change and remove them.
    pub preview_colors: Vec<[u8; 3]>,
    /// Which of `preview_colors` the preview uses.
    pub preview_color: usize,
    /// Use the half light, half dark background instead.
    pub preview_split: bool,
    pub hotkeys: Hotkeys,
    pub profiles: Vec<Profile>,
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
            preview_colors: default_preview_colors(),
            preview_color: 0,
            preview_split: false,
            hotkeys: Hotkeys::default(),
            profiles: default_profiles(),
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
        cfg.sanitize();
        cfg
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
        fn bare(n: &str) -> String {
            let n = n.trim().to_ascii_lowercase();
            n.strip_suffix(".exe").unwrap_or(&n).to_string()
        }
        let exe = bare(exe);
        self.profiles
            .iter()
            .position(|p| p.games.iter().any(|g| bare(g) == exe))
    }

    pub fn has_games(&self) -> bool {
        self.profiles.iter().any(|p| !p.games.is_empty())
    }
}

pub fn key_names() -> Vec<String> {
    let mut v: Vec<String> = (1..=12).map(|i| format!("F{i}")).collect();
    v.extend((b'A'..=b'Z').map(|c| (c as char).to_string()));
    v.extend((b'0'..=b'9').map(|c| (c as char).to_string()));
    v.extend(["Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Left", "Up", "Right", "Down"].map(String::from));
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

/// All profiles in one file, for "Save a backup" / "Load a backup".
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Backup {
    app: String,
    profiles: Vec<Profile>,
}

pub fn backup_text(profiles: &[Profile]) -> String {
    let b = Backup { app: format!("Pinpoint {}", env!("CARGO_PKG_VERSION")), profiles: profiles.to_vec() };
    toml::to_string_pretty(&b).unwrap_or_default()
}

/// Profiles from a backup file. Also accepts a whole config.toml.
pub fn read_backup(text: &str) -> Option<Vec<Profile>> {
    let b: Backup = toml::from_str(text).ok()?;
    let mut v = b.profiles;
    if v.is_empty() {
        return None;
    }
    for p in &mut v {
        p.sanitize();
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let back = read_backup(&backup_text(&v)).unwrap();
        assert_eq!(back.len(), v.len());
        assert_eq!(back[5], v[5]);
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
