//! Small Linux helpers shared by the overlay and the window. Everything goes
//! through the X server (on Wayland: XWayland) and plain files. No program is
//! touched, and the screen is never read.

use std::path::{Path, PathBuf};

use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::res::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

use crate::sys::MonitorInfo;
pub use crate::unix::*;

// Words that differ per system.
pub const AUTOSTART: &str = "Start when I log in";
pub const APP_MENU: &str = "app menu";
pub const APP_MENU_HINT: &str = "Find Pinpoint between your other apps";
pub const TRAY_HINT: &str = "Close this window when you're done. Pinpoint keeps running. Start it again to open this window.";
pub const GAME_EXAMPLE: &str = "cs2";
/// Can this system have desktop and menu shortcuts?
pub const SHORTCUTS: bool = true;

/// Regular and bold fonts for the window. The first pair that exists is used.
pub const FONTS: &[(&str, &str)] = &[
    ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"),
    ("/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/noto/NotoSans-Bold.ttf"),
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf", "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf", "/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf"),
];

/// Something to know about global shortcuts on this system.
pub fn hotkey_note() -> Option<&'static str> {
    std::env::var_os("WAYLAND_DISPLAY").is_some().then_some(
        "Your desktop uses Wayland, which may block these shortcuts inside other programs. They always work if you add them in your system's keyboard settings, with the command \"pinpoint --toggle\", \"--next\", \"--move\" or \"--open\".",
    )
}

/// Something to know about the buttons of loadouts on this system.
pub fn button_note() -> Option<&'static str> {
    std::env::var_os("WAYLAND_DISPLAY").is_some().then_some(
        "Your desktop uses Wayland. These buttons work in games that run through XWayland, which is most of them, including Proton and Wine games.",
    )
}

// ------------------------------------------------------------------ X server

pub fn monitors_of(c: &RustConnection, root: Window) -> Vec<MonitorInfo> {
    let found = c.randr_get_monitors(root, true).ok().and_then(|r| r.reply().ok());
    let mut v: Vec<MonitorInfo> = found
        .map(|r| r.monitors)
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let (left, top) = (m.x as i32, m.y as i32);
            MonitorInfo { left, top, right: left + m.width as i32, bottom: top + m.height as i32, primary: m.primary }
        })
        .collect();
    v.sort_by_key(|m| !m.primary);
    if v.is_empty() {
        let s = c.setup().roots.iter().find(|s| s.root == root);
        let (w, h) = s.map(|s| (s.width_in_pixels as i32, s.height_in_pixels as i32)).unwrap_or((1920, 1080));
        v.push(MonitorInfo { left: 0, top: 0, right: w, bottom: h, primary: true });
    }
    // The first one is shown as the main screen.
    v[0].primary = true;
    v
}

/// Monitors with the primary one first.
pub fn monitors() -> Vec<MonitorInfo> {
    match x11rb::connect(None) {
        Ok((c, n)) => monitors_of(&c, c.setup().roots[n].root),
        Err(_) => vec![MonitorInfo { left: 0, top: 0, right: 1920, bottom: 1080, primary: true }],
    }
}

pub fn atom(c: &RustConnection, name: &str) -> Atom {
    c.intern_atom(false, name.as_bytes()).ok().and_then(|r| r.reply().ok()).map(|r| r.atom).unwrap_or(0)
}

/// A property that holds a list of numbers (windows, a process id).
fn numbers(c: &RustConnection, w: Window, property: Atom) -> Vec<u32> {
    let r = c.get_property(false, w, property, AtomEnum::ANY, 0, 4096).ok().and_then(|r| r.reply().ok());
    r.and_then(|r| r.value32().map(|v| v.collect())).unwrap_or_default()
}

/// The program that owns a window. The X server knows the real process id;
/// the one written on the window can be wrong inside a container (Flatpak).
fn pid_of(c: &RustConnection, w: Window) -> Option<u32> {
    let spec = res::ClientIdSpec { client: w, mask: res::ClientIdMask::LOCAL_CLIENT_PID };
    let known = c.res_query_client_ids(&[spec]).ok().and_then(|r| r.reply().ok());
    let known = known.and_then(|r| r.ids.iter().find_map(|i| i.value.first().copied())).filter(|p| *p != 0);
    known.or_else(|| numbers(c, w, atom(c, "_NET_WM_PID")).first().copied())
}

/// The name of a program, from the system's public process list. For a Windows
/// game (Proton, Wine) this is the name of its .exe.
pub fn program_name(pid: u32) -> Option<String> {
    let line = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let first = line.split(|b| *b == 0).next().map(String::from_utf8_lossy).unwrap_or_default();
    let name = name_in(&first);
    if !name.is_empty() {
        return Some(name);
    }
    std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn name_in(command: &str) -> String {
    // Some programs (Chrome) put all their options in the first word.
    let path = command.split(" --").next().unwrap_or_default();
    path.rsplit(['/', '\\']).next().unwrap_or_default().trim().to_string()
}

/// The program in front.
pub fn front_program(c: &RustConnection, root: Window) -> Option<String> {
    let w = numbers(c, root, atom(c, "_NET_ACTIVE_WINDOW")).first().copied().filter(|w| *w != 0)?;
    program_name(pid_of(c, w)?)
}

/// Programs that currently have a window.
pub fn running_apps() -> Vec<String> {
    let Ok((c, n)) = x11rb::connect(None) else { return Vec::new() };
    let windows = numbers(&c, c.setup().roots[n].root, atom(&c, "_NET_CLIENT_LIST"));
    let mut names: Vec<String> = windows.into_iter().filter_map(|w| program_name(pid_of(&c, w)?)).collect();
    names.retain(|n| !n.to_ascii_lowercase().starts_with("pinpoint"));
    names.sort_by_key(|n| n.to_ascii_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

// --------------------------------------------------------------------- files

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn xdg(var: &str, or: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(or))
}

pub fn apps_folder() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("applications")
}

/// The desktop folder has a translated name on many systems.
pub fn desktop_folder() -> Option<PathBuf> {
    let text = std::fs::read_to_string(xdg("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs")).unwrap_or_default();
    let named = text.lines().find_map(|l| l.trim().strip_prefix("XDG_DESKTOP_DIR=")).map(|v| v.trim_matches('"'));
    let dir = match named {
        Some(v) => v.strip_prefix("$HOME/").map(|r| home().join(r)).unwrap_or_else(|| PathBuf::from(v)),
        None => home().join("Desktop"),
    };
    dir.is_dir().then_some(dir)
}

/// The text of a launcher file that starts `exe`.
pub fn launcher(exe: &Path, args: &str) -> String {
    // Two layers of escaping: for the command, and for the file itself.
    let mut path = String::new();
    for c in exe.display().to_string().chars() {
        match c {
            '"' | '`' | '$' | '\\' => path.extend(['\\', c]),
            '%' => path.push_str("%%"),
            _ => path.push(c),
        }
    }
    let path = path.replace('\\', "\\\\");
    format!("[Desktop Entry]\nType=Application\nName=Pinpoint\nComment=Crosshair overlay\nExec=\"{path}\"{args}\nIcon=pinpoint\nTerminal=false\nCategories=Utility;\nStartupWMClass=pinpoint\n")
}

/// The program a launcher file starts.
pub fn launcher_target(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let exec = text.lines().find_map(|l| l.strip_prefix("Exec="))?.trim().replace("\\\\", "\\");
    let Some(quoted) = exec.strip_prefix('"') else {
        return exec.split_whitespace().next().map(String::from);
    };
    let mut out = String::new();
    let mut it = quoted.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => return Some(out),
            // Both mark that the next letter is meant as it is.
            '\\' | '%' => out.extend(it.next()),
            _ => out.push(c),
        }
    }
    None
}

/// Writes a launcher file, and the icon it shows.
pub fn write_launcher(file: &Path, exe: &Path, args: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let icons = xdg("XDG_DATA_HOME", ".local/share").join("icons/hicolor/256x256/apps");
    std::fs::create_dir_all(&icons)?;
    if let Ok(png) = crate::render::logo(256).encode_png() {
        std::fs::write(icons.join("pinpoint.png"), png)?;
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, launcher(exe, args))?;
    // Desktops only open a launcher from the desktop if it may be run.
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))
}

// Starting at login uses the standard autostart folder. It is only written
// when the user flips the switch.

fn autostart_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("autostart/pinpoint.desktop")
}

pub fn autostart_enabled() -> bool {
    autostart_file().exists()
}

pub fn autostart_points_elsewhere(exe: &Path) -> bool {
    launcher_target(&autostart_file()).is_some_and(|t| !crate::shortcut::same_file(Path::new(&t), exe))
}

pub fn set_autostart(on: bool, exe: &Path) {
    let _ = if on { write_launcher(&autostart_file(), exe, " --background") } else { std::fs::remove_file(autostart_file()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_names() {
        assert_eq!(name_in("/usr/bin/cs2"), "cs2");
        assert_eq!(name_in(r"Z:\games\My Game\Game.exe"), "Game.exe");
        assert_eq!(name_in("/opt/google/chrome/chrome --type=renderer --path=/a/b"), "chrome");
    }

    #[test]
    fn launchers_survive_strange_folders() {
        let file = std::env::temp_dir().join(format!("pinpoint-launcher-{}.desktop", std::process::id()));
        for exe in ["/home/me/pinpoint", "/home/me/My Apps/100% $x `y` \"z\" \\ é/pinpoint"] {
            std::fs::write(&file, launcher(Path::new(exe), " --background")).unwrap();
            assert_eq!(launcher_target(&file).as_deref(), Some(exe));
        }
        let _ = std::fs::remove_file(file);
    }
}
