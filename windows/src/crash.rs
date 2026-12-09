//! Crash reports (docs/usage-stats-plan.md in the nukta-bangla-stats repo, ঘ): the counterpart of
//! the macOS and Linux code, with the same rules, sent to Sentry (nukta-bangla-windows).
//!
//! A keyboard has what the person typed in its memory when it fails, so a report says which code,
//! never which data:
//!
//! - where the panic happened (file and line in our source) and the function names of the stack
//!   when the program can read them; never the panic's message (`expect` texts and formatted
//!   values can hold a typed letter), no memory, no variables;
//! - the release, the Windows version, the processor and which program failed: never the app being
//!   typed in, the computer's or the user's name, or a path on this computer (the Sentry project
//!   keeps no IP).
//!
//! Only while ব্যবহারের ডাটা পাঠান is on. The top bar and the settings program report any panic of
//! their own (`install`). The text service runs inside other people's apps, so it sets no hook
//! there: it reports only the panics `tsf::guard` catches in our own code, with the place that
//! called it (`report_caught`). Either way the report is written to `crash-reports\` in the data
//! folder, and the top bar sends what waits there (`flush`) on its hourly tick, never from inside
//! another app. The same failure is written once per process, and no more than `MAX_PENDING` wait.
//!
//! A small client of Sentry's own envelope format rather than the `sentry` crate, so that nothing is
//! sent that this file doesn't build.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{json, Value};

pub const DSN_KEY: &str = "bd21f63603f1bff5976950ec6b36ef37";
pub const ENVELOPE_URL: &str = "https://o4511507127336960.ingest.us.sentry.io/api/4512566461857792/envelope/";
pub const DIRECTORY: &str = "crash-reports";
pub const MAX_PENDING: usize = 20;

static REPORTED: Mutex<Option<HashSet<(String, u32)>>> = Mutex::new(None);

/// One stack frame as it may be sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub function: String,
    pub file: Option<String>,
    pub line: Option<u32>,
}

/// At most the last three parts of a source path, `/`-separated: src/bijoy/mod.rs, or
/// riti-0.1.0/src/lib.rs for a dependency. Never where the code was built.
pub fn short_path(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    parts[parts.len().saturating_sub(3)..].join("/")
}

/// The frames of a `std::backtrace::Backtrace` as printed: `  3: crate::module::function` and,
/// when known, `      at path:line:column` beneath. Without the program's symbols there are no
/// names; those frames are left out.
pub fn parse_backtrace(text: &str) -> Vec<Frame> {
    let mut frames: Vec<Frame> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(at) = line.strip_prefix("at ") {
            if let Some(frame) = frames.last_mut() {
                let mut pieces = at.rsplitn(3, ':');
                let _column = pieces.next();
                let number = pieces.next().and_then(|n| n.parse().ok());
                if let Some(path) = pieces.next() {
                    frame.file = Some(short_path(path));
                    frame.line = number;
                }
            }
        } else if let Some((index, name)) = line.split_once(": ") {
            if index.chars().all(|c| c.is_ascii_digit()) && !name.starts_with('<') && !name.is_empty() {
                // Rust prints frames innermost first; drop the hash suffix (::h0123…).
                let name = match name.rsplit_once("::h") {
                    Some((head, hash)) if hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit()) => head,
                    _ => name,
                };
                frames.push(Frame { function: name.to_owned(), file: None, line: None });
            }
        }
    }
    frames
}

/// The Sentry event: a panic at `file:line` in `process`, with the frames above it. Nothing the
/// panic said.
#[allow(clippy::too_many_arguments)]
pub fn event(
    id: &str, timestamp: u64, process: &str, file: &str, line: u32, frames: &[Frame], version: &str, os: &str,
    arch: &str,
) -> Value {
    // Sentry wants the outermost frame first; the panic's own place is the innermost, last.
    let mut list: Vec<Value> = frames
        .iter()
        .rev()
        .filter(|f| !f.function.starts_with("std::") && !f.function.starts_with("core::"))
        .map(|f| {
            let mut frame = json!({ "function": f.function, "in_app": f.function.starts_with("nukta_bangla") });
            if let Some(file) = &f.file {
                frame["filename"] = file.clone().into();
            }
            if let Some(line) = f.line {
                frame["lineno"] = line.into();
            }
            frame
        })
        .collect();
    list.push(json!({ "function": "<panic>", "filename": short_path(file), "lineno": line, "in_app": true }));
    json!({
        "event_id": id,
        "timestamp": timestamp,
        "platform": "native",
        "level": "fatal",
        "release": format!("nukta-bangla@{version}"),
        "environment": "production",
        "tags": { "process": process },
        "contexts": {
            "os": { "name": "Windows", "version": os },
            "device": { "arch": arch },
        },
        "exception": { "values": [{
            "type": "panic",
            "mechanism": { "type": "panic", "handled": false },
            "stacktrace": { "frames": list },
        }]},
        "sdk": { "name": "nukta-bangla.crash", "version": version },
    })
}

/// Sentry's envelope: a header line, an item line and the event.
pub fn envelope(event: &Value) -> String {
    let header = json!({ "event_id": event["event_id"] });
    format!("{header}\n{}\n{event}", json!({ "type": "event" }))
}

/// True the first time this place fails in this process.
pub fn first_time(file: &str, line: u32) -> bool {
    let mut reported = REPORTED.lock().unwrap_or_else(|e| e.into_inner());
    reported.get_or_insert_with(HashSet::new).insert((file.to_owned(), line))
}

/// Writes the report to wait in `directory`\crash-reports; the oldest go beyond MAX_PENDING.
pub fn save(directory: &Path, event: &Value) -> Option<PathBuf> {
    let folder = directory.join(DIRECTORY);
    std::fs::create_dir_all(&folder).ok()?;
    let mut waiting: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&folder)
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()))
        .collect();
    waiting.sort();
    for (_, old) in waiting.iter().take((waiting.len() + 1).saturating_sub(MAX_PENDING)) {
        let _ = std::fs::remove_file(old);
    }
    let path = folder.join(format!("{}.json", event["event_id"].as_str()?));
    std::fs::write(&path, event.to_string()).ok()?;
    Some(path)
}

/// Sends every waiting report with `send` (true once Sentry has it) and removes it once sent;
/// while the setting is off, removes them unsent.
pub fn flush(directory: &Path, enabled: bool, mut send: impl FnMut(&Value) -> bool) {
    let Ok(entries) = std::fs::read_dir(directory.join(DIRECTORY)) else { return };
    for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let report = std::fs::read(&path).ok().and_then(|d| serde_json::from_slice::<Value>(&d).ok());
        if let (Some(report), true) = (&report, enabled) {
            if !send(report) {
                continue;
            }
        }
        let _ = std::fs::remove_file(&path);
    }
}

/// A new event id: 32 hex digits from the system's random number generator.
#[cfg(windows)]
fn new_id() -> String {
    crate::usage::uuid_from(crate::usage::random_bytes()).replace('-', "")
}

/// Writes a report of a panic at `location`, if the setting is on and this place hasn't failed in
/// this process before.
#[cfg(windows)]
fn write(process: &str, location: &std::panic::Location, frames: &[Frame]) {
    let directory = crate::win::data_directory();
    if !crate::settings::Settings::new(&directory).send_usage_stats() || !first_time(location.file(), location.line()) {
        return;
    }
    let event = event(
        &new_id(),
        crate::update::now(),
        process,
        location.file(),
        location.line(),
        frames,
        crate::update::CURRENT,
        &crate::usage::os_version().unwrap_or_default(),
        crate::usage::arch().unwrap_or("x86_64"),
    );
    let _ = save(&directory, &event);
}

/// The top bar and the settings program, which are ours alone: reports any panic, then lets the
/// default hook do what it did before.
#[cfg(windows)]
pub fn install(process: &'static str) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(location) = info.location() {
            let trace = std::backtrace::Backtrace::force_capture().to_string();
            write(process, location, &parse_backtrace(&trace));
        }
        previous(info);
    }));
}

/// The text service: a panic `tsf::guard` caught at `location` (where our code called it), with no
/// hook in the app's process.
#[cfg(windows)]
pub fn report_caught(location: &std::panic::Location) {
    write("text-service", location, &[]);
}

/// The top bar's hourly tick: sends what waits (or, with the setting off, removes it). Blocks while
/// it sends: call it off the UI thread.
#[cfg(windows)]
pub fn flush_pending(directory: &Path, enabled: bool) {
    let auth = format!(
        "Content-Type: application/x-sentry-envelope\r\nX-Sentry-Auth: Sentry sentry_version=7, sentry_key={DSN_KEY}, sentry_client=nukta-bangla.crash/{}\r\n",
        crate::update::CURRENT
    );
    flush(directory, enabled, |report| {
        matches!(crate::update::post(ENVELOPE_URL, &auth, envelope(report).as_bytes()), Some(200..=299))
    });
}
