//! What Linux and macOS share: how the overlay and the window talk to each
//! other. That is a socket in a private folder, with one word per message.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub const MSG_RELOAD: &str = "reload";
pub const MSG_DRAG: &str = "move";
pub const MSG_SETTINGS: &str = "open";
pub const MSG_PAUSE_KEYS: &str = "pause-keys";
pub const MSG_RESUME_KEYS: &str = "resume-keys";
pub const MSG_QUIT: &str = "quit";
pub const MSG_TOGGLE: &str = "toggle";
pub const MSG_NEXT: &str = "next";
/// Followed by the number of the crosshair.
pub const MSG_PICK: &str = "pick ";

/// `pinpoint --toggle` and so on: controls the running overlay from a terminal
/// or from a shortcut in the system settings.
pub const COMMANDS: [(&str, &str); 5] =
    [("--toggle", MSG_TOGGLE), ("--next", MSG_NEXT), ("--move", MSG_DRAG), ("--open", MSG_SETTINGS), ("--quit", MSG_QUIT)];

/// A folder only this user can look into.
fn private_dir() -> PathBuf {
    let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute());
    let dir = run.map(|d| d.join("pinpoint")).unwrap_or_else(|| crate::config::dir().join("run"));
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir);
    dir
}

fn send(to: &str, msg: &str) -> bool {
    let Ok(mut s) = UnixStream::connect(private_dir().join(to)) else { return false };
    let _ = s.set_write_timeout(Some(Duration::from_millis(500)));
    msg.is_empty() || s.write_all(format!("{msg}\n").as_bytes()).is_ok()
}

/// Sends a message to the overlay. Returns false if it is not running.
pub fn notify(msg: &str) -> bool {
    send("overlay.sock", msg)
}

pub fn overlay_running() -> bool {
    send("overlay.sock", "")
}

/// Holds a lock for as long as this process lives.
fn claim(name: &str) -> bool {
    let Ok(f) = File::create(private_dir().join(name)) else { return true };
    let free = !matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock));
    // Closing the file would give the lock back.
    std::mem::forget(f);
    free
}

pub fn claim_overlay() -> bool {
    claim("overlay.lock")
}

/// True if no other settings window is open.
pub fn claim_settings_window() -> bool {
    claim("window.lock")
}

fn read_from(s: UnixStream) -> Option<String> {
    // macOS refuses this when the sender has already left; the message is still
    // there to read.
    let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
    let mut line = String::new();
    BufReader::new(s.take(64)).read_line(&mut line).ok()?;
    let line = line.trim().to_string();
    (!line.is_empty()).then_some(line)
}

/// Calls `f` for every message, on its own thread that sleeps in between.
fn serve(name: &str, f: impl Fn(String) + Send + 'static) {
    let path = private_dir().join(name);
    // Left over from a crash: the lock says nobody is using it.
    let _ = std::fs::remove_file(&path);
    let Ok(l) = UnixListener::bind(path) else { return };
    std::thread::spawn(move || l.incoming().flatten().filter_map(read_from).for_each(f));
}

/// Calls `f` for every message to the overlay.
pub fn on_message(f: impl Fn(String) + Send + 'static) {
    serve("overlay.sock", f);
}

/// Calls `f` when the window is asked to come to the front.
pub fn on_focus_request(f: impl Fn() + Send + 'static) {
    serve("window.sock", move |_| f());
}

/// Brings the settings window to the front. Returns false if it isn't open.
pub fn focus_settings() -> bool {
    send("window.sock", "focus")
}

/// Opens the settings window, or brings it to the front.
pub fn open_settings() {
    if !focus_settings() {
        if let Ok(exe) = std::env::current_exe() {
            run(Command::new(exe).arg("--settings"));
        }
    }
}

/// Starts a program and cleans up after it when it ends.
pub fn run(c: &mut Command) {
    if let Ok(mut child) = c.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

const OPENER: &str = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };

/// Opens one of the app's own fixed https links in the default browser.
pub fn open_url(url: &str) {
    if url.starts_with("https://github.com/") {
        run(Command::new(OPENER).arg(url));
    }
}

pub fn open_folder(dir: &Path) {
    run(Command::new(OPENER).arg(dir));
}

/// How a typed program name is stored in the games list.
pub fn game_name(typed: &str) -> String {
    typed.trim().to_string()
}

pub enum Start {
    /// Nothing left to do: another overlay is running and got the message.
    Done,
    /// This process is the overlay now.
    Run { background: bool },
}

/// What to do with the command line when no window is asked for.
pub fn start() -> Start {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some((_, msg)) = COMMANDS.iter().find(|(a, _)| args.iter().any(|x| x == a)) {
        if notify(msg) || *msg == MSG_QUIT {
            return Start::Done;
        }
    } else if overlay_running() {
        notify(MSG_SETTINGS);
        return Start::Done;
    }
    if !claim_overlay() {
        return Start::Done;
    }
    if let Ok(exe) = std::env::current_exe() {
        crate::update::clean_up(&exe);
    }
    Start::Run { background: args.iter().any(|a| a == "--background") }
}
