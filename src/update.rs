//! Tells the user when a newer release exists on GitHub.
//!
//! The app never downloads or replaces program files itself. It reads one
//! small JSON answer from the GitHub API (only while the settings window is
//! open, and only if the user leaves "Check for updates" on). The Download
//! button opens the release page in the browser, where the user downloads the
//! new version like any other file.
//!
//! Older versions (1.x) downloaded the new exe and swapped it in place. That
//! "download an exe, rename the running exe, start the new one" pattern is
//! exactly what trojan droppers do, and it made antivirus heuristics flag the
//! app. It is gone for good.

use std::ffi::c_void;
use std::path::Path;

use windows::core::{w, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

use crate::win::wide;

pub const REPOSITORY: &str = "ONCExDEV/crosshair";
pub const RELEASES_PAGE: &str = "https://github.com/ONCExDEV/crosshair/releases/latest";
pub const PROJECT_PAGE: &str = "https://github.com/ONCExDEV/crosshair";

pub type Version = (u32, u32, u32);

pub fn parse(v: &str) -> Option<Version> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.');
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

pub fn current() -> Version {
    parse(env!("CARGO_PKG_VERSION")).unwrap_or((0, 0, 0))
}

pub fn show(v: Version) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

/// Closes a WinHTTP handle when dropped.
struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// GET a small JSON document from api.github.com. No redirects are followed.
fn get_json(path: &str) -> Result<(u16, Vec<u8>), String> {
    unsafe {
        let agent = wide(&format!("Pinpoint/{}", env!("CARGO_PKG_VERSION")));
        let session = Handle(WinHttpOpen(PCWSTR(agent.as_ptr()), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if session.0.is_null() {
            return Err("Could not start a network session.".into());
        }
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 15_000);
        let conn = Handle(WinHttpConnect(session.0, w!("api.github.com"), INTERNET_DEFAULT_HTTPS_PORT, 0));
        if conn.0.is_null() {
            return Err("Could not connect to GitHub.".into());
        }
        let wpath = wide(path);
        let req = Handle(WinHttpOpenRequest(conn.0, w!("GET"), PCWSTR(wpath.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null_mut(), WINHTTP_FLAG_SECURE));
        if req.0.is_null() {
            return Err("Could not start the request.".into());
        }
        let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
        let _ = WinHttpSetOption(Some(req.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never));
        let hdr: Vec<u16> = "Accept: application/vnd.github+json\r\n".encode_utf16().collect();
        let _ = WinHttpAddRequestHeaders(req.0, &hdr, WINHTTP_ADDREQ_FLAG_ADD);
        WinHttpSendRequest(req.0, None, None, 0, 0, 0).map_err(|_| "Could not reach GitHub. Check your internet connection.".to_string())?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(|_| "GitHub did not answer.".to_string())?;

        let mut status: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut status as *mut u32 as *mut c_void), &mut len, std::ptr::null_mut())
            .map_err(|_| "Unreadable answer from GitHub.".to_string())?;

        let mut body = Vec::new();
        let mut chunk = vec![0u8; 16 * 1024];
        loop {
            let mut read = 0u32;
            WinHttpReadData(req.0, chunk.as_mut_ptr() as *mut c_void, chunk.len() as u32, &mut read).map_err(|_| "The answer was interrupted.".to_string())?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
            // A release description is a few KB; anything this big is not one.
            if body.len() > 2 * 1024 * 1024 {
                return Err("Unexpected answer from GitHub.".into());
            }
        }
        Ok((status as u16, body))
    }
}

/// Returns the newest version on GitHub if it is newer than this one.
pub fn check() -> Result<Option<String>, String> {
    let (status, body) = get_json(&format!("/repos/{REPOSITORY}/releases/latest"))?;
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(format!("GitHub answered with status {status}."));
    }
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|_| "Unexpected answer from GitHub.".to_string())?;
    let tag = json["tag_name"].as_str().ok_or("Unexpected answer from GitHub.")?;
    let latest = parse(tag).ok_or_else(|| format!("Unexpected version \"{tag}\" on GitHub."))?;
    Ok((latest > current()).then(|| show(latest)))
}

/// Removes files left behind by the 1.x self-updater.
pub fn clean_up(exe: &Path) {
    for ext in [".old", ".download"] {
        let mut s = exe.as_os_str().to_owned();
        s.push(ext);
        let _ = std::fs::remove_file(std::path::PathBuf::from(s));
    }
}
