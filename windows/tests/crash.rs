//! Crash reports: where it failed and the function names, never what the panic said or what was
//! typed; nothing sent while the setting is off.

use std::fs;
use std::path::PathBuf;

use nukta_bangla::crash::{envelope, event, first_time, flush, parse_backtrace, save, short_path, Frame, MAX_PENDING};
use serde_json::Value;

fn fresh_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("nukta-windows-crash-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

const TRACE: &str = r"   0: std::backtrace_rs::backtrace::trace
   1: std::panicking::begin_panic_handler
             at /rustc/abc/library/std/src/panicking.rs:665:5
   2: nukta_bangla::bijoy::Engine::process::h0123456789abcdef
             at D:\a\nukta-bangla-keyboard\windows\src\bijoy\mod.rs:120:17
   3: <unknown>
   4: NuktaBangla::app::bar_procedure
             at C:\Users\runneradmin\work\windows\src\bin\bar.rs:1460:9
";

fn sample() -> Value {
    let frames = parse_backtrace(TRACE);
    event("0123456789abcdef0123456789abcdef", 1_700_000_000, "bar", r"src\bijoy\mod.rs", 120, &frames, "1.0.6",
          "10.0.26100", "x86_64")
}

#[test]
fn the_backtrace_keeps_names_and_short_paths() {
    let frames = parse_backtrace(TRACE);
    assert_eq!(frames.len(), 4);
    assert_eq!(frames[2], Frame {
        function: "nukta_bangla::bijoy::Engine::process".to_owned(),
        file: Some("src/bijoy/mod.rs".to_owned()),
        line: Some(120),
    });
    assert_eq!(frames[3].file.as_deref(), Some("src/bin/bar.rs"));
    assert_eq!(short_path(r"C:\Users\harun\.cargo\registry\src\riti-0.1.0\src\lib.rs"), "riti-0.1.0/src/lib.rs");
}

#[test]
fn the_event_holds_only_the_place_and_the_frames() {
    let report = sample();
    let mut keys: Vec<&str> = report.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["contexts", "environment", "event_id", "exception", "level", "platform", "release", "sdk", "tags", "timestamp"]);
    let exception = &report["exception"]["values"][0];
    assert_eq!(exception["type"], "panic");
    assert!(exception.get("value").is_none(), "never what the panic said");
    let frames = exception["stacktrace"]["frames"].as_array().unwrap();
    // Outermost first, without std's own frames; the panic's place last.
    assert_eq!(frames.first().unwrap()["function"], "NuktaBangla::app::bar_procedure");
    assert_eq!(frames.last().unwrap()["filename"], "src/bijoy/mod.rs");
    assert_eq!(frames.last().unwrap()["lineno"], 120);
    assert!(frames.iter().all(|f| !f["function"].as_str().unwrap().starts_with("std::")));
    let text = envelope(&report);
    for leaked in ["Users", "runneradmin", r"D:\a"] {
        assert!(!text.contains(leaked), "{leaked} in {text}");
    }
    assert_eq!(text.lines().count(), 3);
}

#[test]
fn a_place_is_reported_once_per_process() {
    assert!(first_time("src/x.rs", 7));
    assert!(!first_time("src/x.rs", 7));
    assert!(first_time("src/x.rs", 8));
}

#[test]
fn waiting_reports_are_sent_then_removed_or_removed_unsent_when_off() {
    let directory = fresh_directory("flush");
    save(&directory, &sample()).unwrap();
    let mut sent = 0;
    flush(&directory, true, |_| false);
    flush(&directory, true, |_| { sent += 1; true });
    assert_eq!(sent, 1, "a failed send waits for the next tick");
    assert_eq!(fs::read_dir(directory.join("crash-reports")).unwrap().count(), 0);

    save(&directory, &sample()).unwrap();
    flush(&directory, false, |_| panic!("nothing is sent while off"));
    assert_eq!(fs::read_dir(directory.join("crash-reports")).unwrap().count(), 0);
}

#[test]
fn no_more_than_max_pending_wait() {
    let directory = fresh_directory("pending");
    for n in 0..MAX_PENDING + 5 {
        let mut report = sample();
        report["event_id"] = format!("{n:032x}").into();
        save(&directory, &report).unwrap();
    }
    assert_eq!(fs::read_dir(directory.join("crash-reports")).unwrap().count(), MAX_PENDING);
}
