//! Desktop and Start menu shortcuts.
//!
//! Nothing here runs by itself: shortcuts are only created, updated or
//! removed when the user asks for it (the welcome screen or Settings).
//! Reading is used to tell whether a shortcut already opens this exe, or
//! still opens another copy (for example an older download saved as
//! `Pinpoint (1).exe`, or the 1.x `crosshair.exe`).

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Desktop,
    StartMenu,
}

pub const PLACES: [Place; 2] = [Place::Desktop, Place::StartMenu];

/// The shortcuts in one place that belong to this app.
#[derive(Default, Clone, Debug)]
pub struct Found {
    /// Shortcuts that open this exe.
    pub current: Vec<PathBuf>,
    /// Shortcuts that open another copy of the app.
    pub other_copy: Vec<PathBuf>,
}

impl Found {
    pub fn has_current(&self) -> bool {
        !self.current.is_empty()
    }
}

#[cfg(windows)]
use windows_links::*;

/// Windows .lnk files.
#[cfg(windows)]
mod windows_links {
    use super::Place;
    use crate::win::wide;
    use std::path::{Path, PathBuf};
    use windows::core::{Interface, GUID, PCWSTR};
    use windows::Win32::Foundation::TRUE;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, SHGetKnownFolderPath, ShellLink, FOLDERID_Desktop, FOLDERID_Programs, KF_FLAG_DEFAULT};

    pub const EXTENSION: &str = "lnk";

    fn com() {
        unsafe {
            // Already initialized on this thread is fine too.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
    }

    fn known_folder(id: &GUID) -> Option<PathBuf> {
        unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s.map(PathBuf::from)
        }
    }

    pub fn folder(place: Place) -> Option<PathBuf> {
        match place {
            Place::Desktop => known_folder(&FOLDERID_Desktop),
            Place::StartMenu => known_folder(&FOLDERID_Programs),
        }
    }

    fn shell_link() -> Result<IShellLinkW, String> {
        com();
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.map_err(|e| format!("Windows could not make a shortcut ({e})."))
    }

    /// The program a .lnk file opens.
    pub fn target(lnk: &Path) -> Option<String> {
        let link = shell_link().ok()?;
        unsafe {
            let file: IPersistFile = link.cast().ok()?;
            let w = wide(&lnk.display().to_string());
            file.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?;
            let mut buf = [0u16; 1024];
            link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            (n > 0).then(|| String::from_utf16_lossy(&buf[..n]))
        }
    }

    /// Writes `lnk` so it opens `exe`. Replaces the file if it exists.
    pub fn write(lnk: &Path, exe: &Path) -> Result<(), String> {
        let link = shell_link()?;
        let exe_w = wide(&exe.display().to_string());
        let dir_w = wide(&exe.parent().map(|d| d.display().to_string()).unwrap_or_default());
        let desc = wide("Pinpoint crosshair overlay");
        let lnk_w = wide(&lnk.display().to_string());
        unsafe {
            link.SetPath(PCWSTR(exe_w.as_ptr())).map_err(|e| format!("Could not set the shortcut target ({e})."))?;
            let _ = link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()));
            let _ = link.SetDescription(PCWSTR(desc.as_ptr()));
            let _ = link.SetIconLocation(PCWSTR(exe_w.as_ptr()), 0);
            let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
            file.Save(PCWSTR(lnk_w.as_ptr()), TRUE).map_err(|e| format!("Could not save the shortcut ({e})."))?;
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
use linux_links::*;

/// Linux .desktop files.
#[cfg(target_os = "linux")]
mod linux_links {
    use super::Place;
    use crate::linux;
    use std::path::{Path, PathBuf};

    pub use crate::linux::launcher_target as target;
    pub const EXTENSION: &str = "desktop";

    pub fn folder(place: Place) -> Option<PathBuf> {
        match place {
            Place::Desktop => linux::desktop_folder(),
            Place::StartMenu => Some(linux::apps_folder()),
        }
    }

    pub fn write(file: &Path, exe: &Path) -> Result<(), String> {
        linux::write_launcher(file, exe, "").map_err(|e| format!("Could not save the shortcut ({e})."))
    }
}

#[cfg(target_os = "macos")]
use no_links::*;

/// On macOS the app simply lives in Applications.
#[cfg(target_os = "macos")]
mod no_links {
    use super::Place;
    use std::path::{Path, PathBuf};

    pub const EXTENSION: &str = "-";

    pub fn folder(_: Place) -> Option<PathBuf> {
        None
    }

    pub fn target(_: &Path) -> Option<String> {
        None
    }

    pub fn write(_: &Path, _: &Path) -> Result<(), String> {
        Err("Drag Pinpoint to Applications instead.".into())
    }
}

/// True when both paths name the same file. Resolves short (8.3) names such
/// as `RUNNER~1`, so `C:\Users\RUNNER~1\a.exe` matches `C:\Users\runneradmin\a.exe`.
pub fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x.as_os_str().to_string_lossy().to_lowercase() == y.as_os_str().to_string_lossy().to_lowercase(),
        _ => a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase(),
    }
}

/// Is this a program name the app has shipped under?
fn is_app_exe(path: &str) -> bool {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if cfg!(windows) {
        name == "crosshair.exe" || (name.starts_with("pinpoint") && name.ends_with(".exe"))
    } else {
        name.starts_with("pinpoint")
    }
}

/// Looks at the shortcuts directly in `dir`.
pub fn scan_dir(dir: &Path, exe: &Path) -> Found {
    let mut found = Found::default();
    let Ok(entries) = std::fs::read_dir(dir) else { return found };
    for e in entries.flatten() {
        let p = e.path();
        if !p.extension().map(|x| x.eq_ignore_ascii_case(EXTENSION)).unwrap_or(false) {
            continue;
        }
        let Some(t) = target(&p) else { continue };
        if same_file(Path::new(&t), exe) {
            found.current.push(p);
        } else if is_app_exe(&t) {
            found.other_copy.push(p);
        }
    }
    found
}

pub fn scan(place: Place, exe: &Path) -> Found {
    folder(place).map(|d| scan_dir(&d, exe)).unwrap_or_default()
}

/// Makes `place` open this exe: updates shortcuts that open another copy,
/// or creates `Pinpoint.lnk` when there are none.
pub fn add(place: Place, exe: &Path) -> Result<(), String> {
    let found = scan(place, exe);
    if found.has_current() {
        return Ok(());
    }
    if !found.other_copy.is_empty() {
        return found.other_copy.iter().try_for_each(|lnk| write(lnk, exe));
    }
    let dir = folder(place).ok_or("Could not find the folder for the shortcut.")?;
    let name = if cfg!(windows) { crate::APP_NAME.to_string() } else { crate::APP_NAME.to_lowercase() };
    write(&dir.join(format!("{name}.{EXTENSION}")), exe)
}

/// Points every shortcut that opens another copy at this exe instead.
pub fn update_other_copies(place: Place, exe: &Path) -> Result<usize, String> {
    let found = scan(place, exe);
    found.other_copy.iter().try_for_each(|lnk| write(lnk, exe))?;
    Ok(found.other_copy.len())
}

/// Removes the shortcuts in `place` that open this exe.
pub fn remove(place: Place, exe: &Path) {
    for lnk in scan(place, exe).current {
        let _ = std::fs::remove_file(lnk);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn write_read_and_classify_shortcuts() {
        let dir = std::env::temp_dir().join(format!("pinpoint-shortcut-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let me = dir.join("Pinpoint.exe");
        let old = dir.join("crosshair.exe");
        let other_app = Path::new(r"C:\Windows\notepad.exe");
        for exe in [&me, &old] {
            std::fs::write(exe, b"MZ").unwrap();
        }

        write(&dir.join("mine.lnk"), &me).unwrap();
        write(&dir.join("old.lnk"), &old).unwrap();
        write(&dir.join("notepad.lnk"), other_app).unwrap();
        assert!(same_file(Path::new(&target(&dir.join("mine.lnk")).unwrap()), &me));

        let f = scan_dir(&dir, &me);
        assert_eq!(f.current.len(), 1);
        assert_eq!(f.other_copy.len(), 1, "notepad is not ours");

        // Updating the old one makes both open this exe.
        write(&f.other_copy[0], &me).unwrap();
        let f = scan_dir(&dir, &me);
        assert_eq!((f.current.len(), f.other_copy.len()), (2, 0));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn short_and_long_names_are_the_same_file() {
        use crate::win::wide;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetShortPathNameW;
        let dir = std::env::temp_dir().join(format!("pinpoint long folder name {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Pinpoint.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let long = wide(&exe.display().to_string());
        let mut buf = [0u16; 1024];
        let n = unsafe { GetShortPathNameW(PCWSTR(long.as_ptr()), Some(&mut buf)) } as usize;
        let short = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
        assert!(n > 0);
        assert!(same_file(&short, &exe), "{} vs {}", short.display(), exe.display());
        assert!(!same_file(&dir.join("other.exe"), &exe));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_names() {
        assert!(is_app_exe(r"C:\Users\x\Downloads\Pinpoint (1).exe"));
        assert!(is_app_exe(r"D:\Games\crosshair.exe"));
        assert!(!is_app_exe(r"C:\Program Files\CrosshairX\CrosshairX.exe"));
        assert!(!is_app_exe(r"C:\Windows\notepad.exe"));
    }
}
