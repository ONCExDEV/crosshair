//! Small macOS helpers shared by the overlay and the window. Only public
//! system calls that need no special permission: no screen recording, no
//! accessibility access, no keyboard hook.

use std::path::{Path, PathBuf};

use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};

use crate::sys::MonitorInfo;
pub use crate::unix::*;

// Words that differ per system.
pub const AUTOSTART: &str = "Start when I log in";
pub const APP_MENU: &str = "app menu";
pub const APP_MENU_HINT: &str = "";
pub const TRAY_HINT: &str = "Close this window when you're done. Pinpoint keeps running: look for its icon in the menu bar, at the top right of your screen.";
pub const GAME_EXAMPLE: &str = "cs2";
/// The app lives in Applications; there is nothing to make a shortcut for.
pub const SHORTCUTS: bool = false;

/// Regular and bold fonts for the window. The first pair that exists is used.
pub const FONTS: &[(&str, &str)] = &[("/System/Library/Fonts/Supplemental/Arial.ttf", "/System/Library/Fonts/Supplemental/Arial Bold.ttf")];

/// Something to know about global shortcuts on this system.
pub fn hotkey_note() -> Option<&'static str> {
    None
}

/// Something to know about the buttons of loadouts on this system.
pub fn button_note() -> Option<&'static str> {
    None
}

// ------------------------------------------------------------------- screens

#[repr(C)]
#[derive(Clone, Copy)]
struct CgRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> CgRect;
    fn CGMainDisplayID() -> u32;
}

/// Monitors with the main one first. Sizes are in points, counted from the top
/// left of the main screen.
pub fn monitors() -> Vec<MonitorInfo> {
    let (mut ids, mut n) = ([0u32; 16], 0u32);
    let ok = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut n) } == 0;
    let main = unsafe { CGMainDisplayID() };
    let mut v: Vec<MonitorInfo> = ids[..if ok { n as usize } else { 0 }]
        .iter()
        .map(|id| {
            let r = unsafe { CGDisplayBounds(*id) };
            MonitorInfo { left: r.x as i32, top: r.y as i32, right: (r.x + r.w) as i32, bottom: (r.y + r.h) as i32, primary: *id == main }
        })
        .collect();
    v.sort_by_key(|m| !m.primary);
    if v.is_empty() {
        v.push(MonitorInfo { left: 0, top: 0, right: 1920, bottom: 1080, primary: true });
    }
    v
}

// ------------------------------------------------------------------ programs

fn name_of(app: &NSRunningApplication) -> Option<String> {
    let path = app.executableURL()?.path()?.to_string();
    let name = path.rsplit('/').next()?.to_string();
    (!name.is_empty()).then_some(name)
}

/// The program in front.
pub fn front_program() -> Option<String> {
    name_of(&*NSWorkspace::sharedWorkspace().frontmostApplication()?)
}

/// Programs that are open and have a place in the Dock.
pub fn running_apps() -> Vec<String> {
    let apps = NSWorkspace::sharedWorkspace().runningApplications();
    let mut names: Vec<String> = apps.iter().filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular).filter_map(|a| name_of(&a)).collect();
    names.retain(|n| !n.to_ascii_lowercase().starts_with("pinpoint") && n != "Finder");
    names.sort_by_key(|n| n.to_ascii_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

// ------------------------------------------------------------ start at login

// Starting at login uses the standard folder for it. It is only written when
// the user flips the switch.

const LABEL: &str = "io.github.oncexdev.pinpoint";

fn autostart_file() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Library/LaunchAgents").join(format!("{LABEL}.plist"))
}

fn plist(exe: &Path) -> String {
    let path = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\t<key>Label</key>\n\t<string>{LABEL}</string>\n\t<key>ProgramArguments</key>\n\t<array>\n\
         \t\t<string>{path}</string>\n\t\t<string>--background</string>\n\t</array>\n\t<key>RunAtLoad</key>\n\t<true/>\n</dict>\n</plist>\n"
    )
}

fn plist_target(text: &str) -> Option<String> {
    let list = text.split("<array>").nth(1)?;
    let path = list.split("<string>").nth(1)?.split("</string>").next()?;
    Some(path.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

pub fn autostart_enabled() -> bool {
    autostart_file().exists()
}

pub fn autostart_points_elsewhere(exe: &Path) -> bool {
    let target = std::fs::read_to_string(autostart_file()).ok().and_then(|t| plist_target(&t));
    target.is_some_and(|t| !crate::shortcut::same_file(Path::new(&t), exe))
}

pub fn set_autostart(on: bool, exe: &Path) {
    let file = autostart_file();
    if on {
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, plist(exe));
    } else {
        let _ = std::fs::remove_file(file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_file_round_trip() {
        let exe = "/Applications/A & B <x>/Pinpoint.app/Contents/MacOS/pinpoint";
        assert_eq!(plist_target(&plist(Path::new(exe))).as_deref(), Some(exe));
    }

    #[test]
    fn there_is_always_a_main_screen() {
        let m = monitors();
        assert!(m[0].primary && m[0].w() > 0 && m[0].h() > 0);
    }
}
