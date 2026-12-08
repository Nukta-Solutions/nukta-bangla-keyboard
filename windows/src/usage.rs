//! Anonymous usage statistics ("ব্যবহারের ডাটা পাঠান"; docs/usage-stats-plan.md in the
//! nukta-bangla-stats repo, গ): the counterpart of the macOS and Linux code, with the same rules.
//!
//! - Once a day the top bar sends one ping with exactly the six fields the server accepts: a
//!   random install id, the platform, this version, the Windows version, the processor and the
//!   picked layout.
//! - Never anything typed, nothing about the keys (not even how many: counting key presses was
//!   dropped on 2026-12-07), not which app, and nothing about the person or the computer (name,
//!   user, paths).
//! - While the setting is off nothing is sent.
//! - A failed ping is dropped without a word; the next day's tries again.
//!
//! The top bar keeps the id and the time of the last ping in a file. It opens the file alone (no
//! sharing), so a second copy of the bar can't take the same day's ping:
//!
//! ```text
//! %APPDATA%\Nukta Bangla\usage.json   {"id": "…", "lastPing": 0}
//! ```

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};

use crate::settings::Layout;
use crate::update::DAY;

pub const FILE_NAME: &str = "usage.json";
pub const PING_URL: &str = "https://nukta-bangla-keyboard.nukta.app/ping";
/// The uninstall signal: one, sent as the keyboard is removed (`send_uninstall`).
pub const UNINSTALL_URL: &str = "https://nukta-bangla-keyboard.nukta.app/uninstall";

/// What usage.json holds. Key counts a 1.0.6 test build left there are read past and, at the
/// next write, dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// The install id, made for the first ping and kept for good.
    pub id: Option<String>,
    /// When the last ping was tried, successful or not.
    pub last_ping: u64,
}

impl Usage {
    pub fn parse(data: &[u8]) -> Usage {
        let value: Value = serde_json::from_slice(data).unwrap_or(Value::Null);
        Usage {
            id: value.get("id").and_then(Value::as_str).filter(|id| is_uuid_v4(id)).map(str::to_owned),
            last_ping: value.get("lastPing").and_then(Value::as_u64).unwrap_or(0),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut value = json!({ "lastPing": self.last_ping });
        if let Some(id) = &self.id {
            value["id"] = id.clone().into();
        }
        value
    }

    /// A day has passed since the last ping was tried.
    pub fn ping_due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_ping) >= DAY || self.last_ping > now
    }

    /// Takes the day's ping if one is due: marks it tried and returns the id to send. `new_id`
    /// makes the id the first time; without one there is no ping.
    pub fn take_ping(&mut self, now: u64, new_id: impl FnOnce() -> Option<String>) -> Option<String> {
        if !self.ping_due(now) {
            return None;
        }
        self.last_ping = now;
        if self.id.is_none() {
            self.id = new_id();
        }
        self.id.clone()
    }
}

/// The ping's body: exactly the server's six fields, nothing more.
pub fn ping_json(id: &str, version: &str, os: &str, arch: &str, layout: Layout) -> Value {
    json!({
        "id": id,
        "platform": "windows",
        "version": version,
        "os": os,
        "arch": arch,
        "layout": layout.name(),
    })
}

/// The uninstall signal's body: the install id, the platform and this version, nothing more.
pub fn uninstall_json(id: &str, version: &str) -> Value {
    json!({ "id": id, "platform": "windows", "version": version })
}

/// The install id usage.json holds, without making one: an install that never sent a ping has no
/// id, and no uninstall signal either.
pub fn saved_id(directory: &Path) -> Option<String> {
    std::fs::read(directory.join(FILE_NAME)).ok().and_then(|data| Usage::parse(&data).id)
}

/// A UUID version 4 from 16 random bytes, lower case.
pub fn uuid_from(mut bytes: [u8; 16]) -> String {
    bytes[6] = (bytes[6] & 0x0F) | 0x40; // version 4
    bytes[8] = (bytes[8] & 0x3F) | 0x80; // RFC 4122 variant
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

/// The shape the server accepts for `id`.
pub fn is_uuid_v4(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(i, b)| if [8, 13, 18, 23].contains(&i) { *b == b'-' } else { b.is_ascii_hexdigit() })
        && bytes[14] == b'4'
        && matches!(bytes[19].to_ascii_lowercase(), b'8' | b'9' | b'a' | b'b')
}

/// The processor, as the server names it; None for any other, which sends no ping.
pub const ARCH: Option<&str> = if cfg!(target_arch = "x86_64") {
    Some("x86_64")
} else if cfg!(target_arch = "aarch64") {
    Some("arm64")
} else {
    None
};

// MARK: The file

/// Opens usage.json for this process alone, waiting a little while another process has it.
fn open_alone(path: &Path) -> Option<File> {
    for _ in 0..20 {
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        match options.open(path) {
            Ok(file) => return Some(file),
            // Another process has it (ERROR_SHARING_VIOLATION): try again shortly.
            Err(error) if error.raw_os_error() == Some(32) => std::thread::sleep(Duration::from_millis(5)),
            // Anything else (no folder, or an app's sandbox keeps it out) won't get better.
            Err(_) => return None,
        }
    }
    None
}

/// Reads usage.json, lets `f` change it, and writes it back, with no other process in between.
/// The file as written, or None if it couldn't be opened.
pub fn update_file(directory: &Path, f: impl FnOnce(&mut Usage)) -> Option<Usage> {
    let mut file = open_alone(&directory.join(FILE_NAME))?;
    let mut data = Vec::new();
    file.read_to_end(&mut data).ok()?;
    let before = Usage::parse(&data);
    let mut usage = before.clone();
    f(&mut usage);
    let stale = serde_json::from_slice::<Value>(&data).ok().as_ref() != Some(&before.to_json());
    if usage != before || (stale && !data.is_empty()) {
        let data = serde_json::to_vec_pretty(&usage.to_json()).ok()?;
        file.seek(SeekFrom::Start(0)).ok()?;
        file.set_len(0).ok()?;
        file.write_all(&data).ok()?;
    }
    Some(usage)
}

// MARK: The ping, from the top bar

/// Sends the day's ping if one is due. Blocks for up to about 20 seconds: call it off the UI
/// thread, and only while the setting is on.
#[cfg(windows)]
pub fn ping_if_due(directory: &Path, layout: Layout, now: u64) {
    let Some(arch) = ARCH else { return };
    let Some(os) = os_version() else { return };
    let mut taken = None;
    update_file(directory, |usage| taken = usage.take_ping(now, new_id));
    let Some(id) = taken else { return };
    let body = ping_json(&id, crate::update::CURRENT, &os, arch, layout).to_string();
    // Sent once; a failure waits for the next day's ping.
    let _ = crate::update::post_json(PING_URL, &body);
}

/// The uninstall signal, once, as the keyboard is removed (`NuktaBanglaSettings.exe
/// --uninstalled`, run by the uninstaller). Only while the setting is on, and only for an install
/// that has an id. Blocks for up to about 30 seconds: the caller waits less.
#[cfg(windows)]
pub fn send_uninstall(directory: &Path) {
    let Some(id) = saved_id(directory) else { return };
    let body = uninstall_json(&id, crate::update::CURRENT).to_string();
    let _ = crate::update::post_json(UNINSTALL_URL, &body);
}

/// A new install id from the system's random number generator.
#[cfg(windows)]
fn new_id() -> Option<String> {
    use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    let mut bytes = [0u8; 16];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then(|| uuid_from(bytes))
}

/// The Windows version, "10.0.26100". RtlGetVersion tells the truth whatever the program's
/// manifest says, unlike GetVersionEx.
#[cfg(windows)]
fn os_version() -> Option<String> {
    use windows::Wdk::System::SystemServices::RtlGetVersion;
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
    let mut info = OSVERSIONINFOW { dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    unsafe { RtlGetVersion(&mut info) }.is_ok().then(|| format!("{}.{}.{}", info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber))
}
