//! Anonymous usage statistics ("ব্যবহারের ডাটা পাঠান"; docs/usage-stats-plan.md in the
//! nukta-bangla-stats repo, গ): the counterpart of the macOS and Linux code, with the same rules.
//!
//! - Once a day the top bar sends one ping with exactly the eight fields the server accepts:
//!   a random install id, the platform, this version, the Windows version, the processor, the
//!   picked layout, and how many keys were typed in each layout since the last ping it took.
//! - Never anything typed, not which keys or in what order, not which app, and nothing about the
//!   person or the computer (name, user, paths). Key presses are only ever two counters.
//! - While the setting is off nothing is counted and nothing is sent, and what was counted before
//!   is thrown away.
//! - A failed ping is dropped without a word; the counts wait for the next day's.
//!
//! The text service counts in each app's process and adds its counts to a file every so often;
//! the top bar reads them from there. Every reader and writer opens the file alone (no sharing),
//! so two processes can never add at once and lose a count:
//!
//! ```text
//! %APPDATA%\Nukta Bangla\usage.json   {"id": "…", "lastPing": 0, "bijoyKeys": 0, "phoneticKeys": 0}
//! ```

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{json, Value};

use crate::settings::Layout;
use crate::update::DAY;

pub const FILE_NAME: &str = "usage.json";
pub const PING_URL: &str = "https://nukta-bangla-keyboard.nukta.app/ping";
/// The most keys one ping may report for a layout (the server refuses more); the rest wait for
/// the next ping.
pub const MAX_KEYS: u64 = 1_000_000;
/// Keys counted in a process before they are added to the file.
pub const FLUSH_EVERY: u64 = 50;

/// Key presses per layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub bijoy: u64,
    pub phonetic: u64,
}

impl Counts {
    pub fn is_empty(&self) -> bool {
        self.bijoy == 0 && self.phonetic == 0
    }

    /// What one ping can carry.
    pub fn capped(&self) -> Counts {
        Counts { bijoy: self.bijoy.min(MAX_KEYS), phonetic: self.phonetic.min(MAX_KEYS) }
    }
}

/// What usage.json holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// The install id, made for the first ping and kept for good.
    pub id: Option<String>,
    /// When the last ping was tried, successful or not.
    pub last_ping: u64,
    /// Counted since the last successful ping.
    pub counts: Counts,
}

impl Usage {
    pub fn parse(data: &[u8]) -> Usage {
        let value: Value = serde_json::from_slice(data).unwrap_or(Value::Null);
        let number = |key: &str| value.get(key).and_then(Value::as_u64).unwrap_or(0);
        Usage {
            id: value.get("id").and_then(Value::as_str).filter(|id| is_uuid_v4(id)).map(str::to_owned),
            last_ping: number("lastPing"),
            counts: Counts { bijoy: number("bijoyKeys"), phonetic: number("phoneticKeys") },
        }
    }

    pub fn to_json(&self) -> Value {
        let mut value = json!({
            "lastPing": self.last_ping,
            "bijoyKeys": self.counts.bijoy,
            "phoneticKeys": self.counts.phonetic,
        });
        if let Some(id) = &self.id {
            value["id"] = id.clone().into();
        }
        value
    }

    /// A day has passed since the last ping was tried.
    pub fn ping_due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_ping) >= DAY || self.last_ping > now
    }

    pub fn add(&mut self, counts: Counts) {
        self.counts.bijoy = self.counts.bijoy.saturating_add(counts.bijoy);
        self.counts.phonetic = self.counts.phonetic.saturating_add(counts.phonetic);
    }

    /// The server took a ping that reported `sent`: only what was typed since stays.
    pub fn sent(&mut self, sent: Counts) {
        self.counts.bijoy = self.counts.bijoy.saturating_sub(sent.bijoy);
        self.counts.phonetic = self.counts.phonetic.saturating_sub(sent.phonetic);
    }

    /// Takes the day's ping if one is due: marks it tried and returns the id and the counts to
    /// send. `new_id` makes the id the first time; without one there is no ping.
    pub fn take_ping(&mut self, now: u64, new_id: impl FnOnce() -> Option<String>) -> Option<(String, Counts)> {
        if !self.ping_due(now) {
            return None;
        }
        self.last_ping = now;
        if self.id.is_none() {
            self.id = new_id();
        }
        Some((self.id.clone()?, self.counts.capped()))
    }
}

/// The ping's body: exactly the server's eight fields, nothing more.
pub fn ping_json(id: &str, version: &str, os: &str, arch: &str, layout: Layout, counts: Counts) -> Value {
    json!({
        "id": id,
        "platform": "windows",
        "version": version,
        "os": os,
        "arch": arch,
        "layout": layout.name(),
        "bijoyKeys": counts.bijoy.min(MAX_KEYS),
        "phoneticKeys": counts.phonetic.min(MAX_KEYS),
    })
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
    if usage != before {
        let data = serde_json::to_vec_pretty(&usage.to_json()).ok()?;
        file.seek(SeekFrom::Start(0)).ok()?;
        file.set_len(0).ok()?;
        file.write_all(&data).ok()?;
    }
    Some(usage)
}

/// The setting is off: what was counted goes.
pub fn forget_counts(directory: &Path) {
    if directory.join(FILE_NAME).exists() {
        update_file(directory, |usage| usage.counts = Counts::default());
    }
}

// MARK: Counting, in the text service

/// This process's keys not yet added to the file.
static PENDING_BIJOY: AtomicU64 = AtomicU64::new(0);
static PENDING_PHONETIC: AtomicU64 = AtomicU64::new(0);

/// A key typed with `layout`. Only the count goes up; the key itself is not kept anywhere. Every
/// `FLUSH_EVERY` keys the counts go to the file.
pub fn count_key(directory: &Path, layout: Layout) {
    let counter = match layout {
        Layout::Bijoy => &PENDING_BIJOY,
        Layout::Phonetic => &PENDING_PHONETIC,
    };
    counter.fetch_add(1, Ordering::Relaxed);
    if PENDING_BIJOY.load(Ordering::Relaxed) + PENDING_PHONETIC.load(Ordering::Relaxed) >= FLUSH_EVERY {
        flush(directory, true);
    }
}

/// Adds this process's counts to the file (`on`), or drops them (the setting is off). Counts that
/// can't be written are dropped too: in an app whose sandbox keeps it out of the file, they never
/// could be, and trying again on every key would slow typing there.
pub fn flush(directory: &Path, on: bool) {
    let pending = Counts {
        bijoy: PENDING_BIJOY.swap(0, Ordering::Relaxed),
        phonetic: PENDING_PHONETIC.swap(0, Ordering::Relaxed),
    };
    if !on || pending.is_empty() {
        return;
    }
    update_file(directory, |usage| usage.add(pending));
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
    let Some((id, counts)) = taken else { return };
    let body = ping_json(&id, crate::update::CURRENT, &os, arch, layout, counts).to_string();
    if crate::update::post_json(PING_URL, &body) == Some(204) {
        update_file(directory, |usage| usage.sent(counts));
    }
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
