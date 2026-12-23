//! Small Windows helpers shared by the daemon and the settings app.
//! Nothing in here touches another process: no OpenProcess, no injection,
//! no memory access, no screen capture.

use std::path::Path;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VkKeyScanW};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::sys::MonitorInfo;

// Words that differ per system.
pub const AUTOSTART: &str = "Start with Windows";
pub const APP_MENU: &str = "Start menu";
pub const APP_MENU_HINT: &str = "Find Pinpoint by typing its name in Start";
pub const TRAY_HINT: &str = "Close this window when you're done. Pinpoint keeps running in the tray (the ^ arrow at the bottom right of the taskbar).";
/// Can this system have desktop and menu shortcuts?
pub const SHORTCUTS: bool = true;
pub const GAME_EXAMPLE: &str = "cs2.exe";

/// Regular and bold fonts for the window. Segoe UI ships with every Windows
/// install, so it costs nothing to ship.
pub const FONTS: &[(&str, &str)] = &[(r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\seguisb.ttf")];

/// Messages understood by the daemon's control window.
pub const MSG_RELOAD: u32 = WM_APP + 1;
pub const MSG_DRAG: u32 = WM_APP + 2;
pub const MSG_SETTINGS: u32 = WM_APP + 3;
/// Release / re-register the global hotkeys while the settings window records a new one.
pub const MSG_PAUSE_KEYS: u32 = WM_APP + 4;
pub const MSG_RESUME_KEYS: u32 = WM_APP + 5;
/// Ask the overlay to exit (used right before an update replaces the exe).
pub const MSG_QUIT: u32 = WM_APP + 6;

/// Kept from 1.x so an old version can still ask this one to quit.
pub const CTL_CLASS: PCWSTR = w!("XhCtl");
/// Title of the overlay's hidden control window. It must differ from the
/// settings window title: 2.0.0 and 2.0.1 used "Pinpoint" for both, so the
/// search for the settings window found the hidden window and showed it.
pub const CTL_TITLE: &str = "Pinpoint overlay";
pub const SETTINGS_TITLE: &str = "Pinpoint";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Monitors with the primary one first.
pub fn monitors() -> Vec<MonitorInfo> {
    unsafe extern "system" fn cb(hm: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<MonitorInfo>);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(hm, &mut mi).as_bool() {
            let r = mi.rcMonitor;
            v.push(MonitorInfo {
                left: r.left,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
                primary: mi.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        TRUE
    }
    let mut v: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| !m.primary);
    if v.is_empty() {
        v.push(MonitorInfo { left: 0, top: 0, right: 1920, bottom: 1080, primary: true });
    }
    v
}

/// pid -> exe name from a process snapshot. This reads the system process
/// list only; it never opens a handle to any other process.
pub fn process_list() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let n = &e.szExeFile;
                let len = n.iter().position(|&c| c == 0).unwrap_or(n.len());
                out.push((e.th32ProcessID, String::from_utf16_lossy(&n[..len])));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

pub fn exe_name(pid: u32) -> Option<String> {
    process_list().into_iter().find(|(p, _)| *p == pid).map(|(_, n)| n)
}

/// Executables that currently own a visible, titled window.
pub fn running_apps() -> Vec<String> {
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let pids = &mut *(lp.0 as *mut Vec<u32>);
        if IsWindowVisible(hwnd).as_bool()
            && GetWindowTextLengthW(hwnd) > 0
            && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
        {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            pids.push(pid);
        }
        TRUE
    }
    let mut pids: Vec<u32> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut pids as *mut _ as isize));
    }
    let procs = process_list();
    let mut names: Vec<String> = procs
        .into_iter()
        .filter(|(p, _)| pids.contains(p))
        .map(|(_, n)| n)
        .filter(|n| {
            let l = n.to_ascii_lowercase();
            !l.starts_with("crosshair") && !l.starts_with("pinpoint") && l != "explorer.exe" && l != "textinputhost.exe" && l != "applicationframehost.exe"
        })
        .collect();
    names.sort_by_key(|n| n.to_ascii_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

/// The daemon's hidden control window. FindWindow does not return it, so
/// walk the top-level windows and compare class names.
pub fn ctl_hwnd() -> Option<HWND> {
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let mut buf = [0u16; 16];
        let n = GetClassNameW(hwnd, &mut buf);
        if n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == "XhCtl" {
            *(lp.0 as *mut Option<HWND>) = Some(hwnd);
            return FALSE;
        }
        TRUE
    }
    let mut found: Option<HWND> = None;
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

fn window_text(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// True when the running overlay is an older version: 1.x ("Crosshair") or
/// 2.0.0/2.0.1 ("Pinpoint", which had the hidden-window bug).
pub fn old_version_running() -> bool {
    ctl_hwnd().map(|h| window_text(h) != CTL_TITLE).unwrap_or(false)
}

/// The settings window, if it is open. Only real settings windows count,
/// never the overlay's own hidden windows.
pub fn settings_hwnd() -> Option<HWND> {
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let class = class_name(hwnd);
        if window_text(hwnd) == SETTINGS_TITLE && class != "XhCtl" && class != "XhOverlay" {
            *(lp.0 as *mut Option<HWND>) = Some(hwnd);
            return FALSE;
        }
        TRUE
    }
    let mut found: Option<HWND> = None;
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

/// Post a message to the running daemon. Returns false if it is not running.
pub fn notify(msg: u32) -> bool {
    match ctl_hwnd() {
        Some(h) => unsafe { PostMessageW(h, msg, WPARAM(0), LPARAM(0)).is_ok() },
        None => false,
    }
}

/// Is the overlay running?
pub fn overlay_running() -> bool {
    ctl_hwnd().is_some()
}

/// True if no other settings window is open.
pub fn claim_settings_window() -> bool {
    single_instance(w!("Local\\XhCrosshairSettings"))
}

/// Not needed here: `focus_settings` finds the window by itself.
pub fn on_focus_request(_: impl Fn() + Send + 'static) {}

/// Something to know about global shortcuts on this system.
pub fn hotkey_note() -> Option<&'static str> {
    None
}

/// Something to know about the buttons of loadouts on this system.
pub fn button_note() -> Option<&'static str> {
    None
}

/// Is this key or mouse button down right now? (`config::button_names`)
/// Asks Windows about this one button. It is not a hook: nothing is
/// installed, and no other key is seen.
pub fn button_down(name: &str) -> bool {
    let down = |vk: i32| vk != 0 && unsafe { GetAsyncKeyState(vk) } < 0;
    let mouse = |left: bool| {
        // Asks for the real button, also when left and right are swapped.
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        down(if left != swapped { 1 } else { 2 })
    };
    match name {
        "Mouse1" => mouse(true),
        "Mouse2" => mouse(false),
        "Mouse3" => down(4),
        "Mouse4" => down(5),
        "Mouse5" => down(6),
        "Shift" => down(0x10),
        "Ctrl" => down(0x11),
        "Alt" => down(0x12),
        "Space" => down(0x20),
        "Tab" => down(0x09),
        "Enter" => down(0x0D),
        "Backspace" => down(0x08),
        _ => match (crate::config::vk(name), name.as_bytes()) {
            // A digit counts on the number pad too.
            (Some(vk), [b'0'..=b'9']) => down(vk as i32) || down(vk as i32 - 0x30 + 0x60),
            (Some(vk), _) => down(vk as i32),
            // Where a sign is depends on the keyboard.
            (None, [c]) => match unsafe { VkKeyScanW(*c as u16) } {
                -1 => false,
                k => down((k & 0xFF) as i32),
            },
            _ => false,
        },
    }
}

/// How a typed program name is stored in the games list.
pub fn game_name(typed: &str) -> String {
    let name = typed.trim();
    if name.to_ascii_lowercase().ends_with(".exe") {
        name.to_string()
    } else {
        format!("{name}.exe")
    }
}

pub fn open_folder(dir: &Path) {
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
}

/// True if this is the first instance with that name.
pub fn single_instance(name: PCWSTR) -> bool {
    unsafe {
        match CreateMutexW(None, false, name) {
            Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
            Err(_) => true,
        }
    }
}

/// Brings the settings window to the front. Returns false if it isn't open.
pub fn focus_settings() -> bool {
    match settings_hwnd() {
        Some(h) => unsafe {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
            true
        },
        None => false,
    }
}

// "Start with Windows" uses the standard per-user Run key. It is only ever
// written when the user flips the switch; the app never rewrites it by itself
// (1.x refreshed it on every start, which looks like a persistence trick).
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Pinpoint");
/// The name 1.x used. Still honored, and removed when the user changes the switch.
const RUN_VALUE_OLD: PCWSTR = w!("Crosshair");

pub fn autostart_enabled() -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_READ, &mut key).is_err() {
            return false;
        }
        let found = [RUN_VALUE, RUN_VALUE_OLD].iter().any(|v| RegQueryValueExW(key, *v, None, None, None, None).is_ok());
        let _ = RegCloseKey(key);
        found
    }
}

/// The command "Start with Windows" runs, if it is on.
pub fn autostart_command() -> Option<String> {
    for v in [RUN_VALUE, RUN_VALUE_OLD] {
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, v, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) };
        if r.is_ok() {
            let n = (len as usize / 2).saturating_sub(1).min(buf.len());
            return Some(String::from_utf16_lossy(&buf[..n]));
        }
    }
    None
}

/// True when "Start with Windows" is on but starts another copy of the app
/// (for example the old crosshair.exe after moving to Pinpoint.exe).
pub fn autostart_points_elsewhere(exe: &Path) -> bool {
    let Some(cmd) = autostart_command() else { return false };
    // The command is `"C:\path\app.exe" --background`.
    let path = match cmd.trim().strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or_default().to_string(),
        None => cmd.split_whitespace().next().unwrap_or_default().to_string(),
    };
    !crate::shortcut::same_file(Path::new(&path), exe)
}

pub fn set_autostart(on: bool, exe: &Path) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_SET_VALUE | KEY_QUERY_VALUE, &mut key).is_err() {
            return;
        }
        let _ = RegDeleteValueW(key, RUN_VALUE_OLD);
        if on {
            // --background keeps the start with Windows quiet: tray only.
            let val = wide(&format!("\"{}\" --background", exe.display()));
            let bytes = std::slice::from_raw_parts(val.as_ptr() as *const u8, val.len() * 2);
            let _ = RegSetValueExW(key, RUN_VALUE, 0, REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(key, RUN_VALUE);
        }
        let _ = RegCloseKey(key);
    }
}

/// Opens one of the app's own fixed https links in the default browser.
pub fn open_url(url: &str) {
    if !url.starts_with("https://github.com/") {
        return;
    }
    let u = wide(url);
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), PCWSTR(u.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}
