//! Usage statistics: the same rules as macOS and Linux (docs/usage-stats-plan.md, গ).

use std::fs;
use std::path::PathBuf;

use nukta_bangla::settings::Layout;
use nukta_bangla::update::DAY;
use nukta_bangla::usage::{
    count_key, flush, forget_counts, is_uuid_v4, ping_json, update_file, uuid_from, Counts, Usage, FILE_NAME,
    FLUSH_EVERY, MAX_KEYS,
};
use serde_json::Value;

fn fresh_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("nukta-windows-usage-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn read(directory: &PathBuf) -> Usage {
    Usage::parse(&fs::read(directory.join(FILE_NAME)).unwrap_or_default())
}

const ID: &str = "6f1c2b9e-0a4d-4c3b-9e8f-1a2b3c4d5e6f";

#[test]
fn the_ping_has_exactly_the_servers_eight_fields() {
    let ping = ping_json(ID, "1.0.6", "10.0.26100", "x86_64", Layout::Bijoy, Counts { bijoy: 1520, phonetic: 0 });
    let object = ping.as_object().unwrap();
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["arch", "bijoyKeys", "id", "layout", "os", "phoneticKeys", "platform", "version"]);
    assert_eq!(ping["id"], ID);
    assert_eq!(ping["platform"], "windows");
    assert_eq!(ping["version"], "1.0.6");
    assert_eq!(ping["os"], "10.0.26100");
    assert_eq!(ping["arch"], "x86_64");
    assert_eq!(ping["layout"], "bijoy");
    assert_eq!(ping["bijoyKeys"], 1520);
    assert_eq!(ping["phoneticKeys"], 0);
    let phonetic = ping_json(ID, "1.0.6", "10.0.26100", "arm64", Layout::Phonetic, Counts::default());
    assert_eq!(phonetic["layout"], "phonetic");
}

#[test]
fn the_ping_never_reports_more_keys_than_the_server_takes() {
    let ping = ping_json(ID, "1.0.6", "10.0.26100", "x86_64", Layout::Phonetic, Counts { bijoy: 5, phonetic: MAX_KEYS + 7 });
    assert_eq!(ping["phoneticKeys"], MAX_KEYS);
    assert_eq!(Counts { bijoy: MAX_KEYS * 3, phonetic: 2 }.capped(), Counts { bijoy: MAX_KEYS, phonetic: 2 });
}

#[test]
fn install_ids_are_uuid_version_4() {
    let id = uuid_from([0xFF; 16]);
    assert!(is_uuid_v4(&id), "{id}");
    assert_eq!(id, "ffffffff-ffff-4fff-bfff-ffffffffffff");
    assert!(is_uuid_v4(&uuid_from([0; 16])));
    assert_eq!(uuid_from([0; 16]), "00000000-0000-4000-8000-000000000000");
    assert!(is_uuid_v4("6F1C2B9E-0A4D-4C3B-9E8F-1A2B3C4D5E6F")); // Swift's are upper case
    assert!(!is_uuid_v4("6f1c2b9e-0a4d-1c3b-9e8f-1a2b3c4d5e6f")); // version 1
    assert!(!is_uuid_v4("not an id"));
    // A damaged id in the file is not sent: a new one is made.
    assert_eq!(Usage::parse(br#"{"id": "C:\\Users\\name"}"#).id, None);
}

#[test]
fn a_ping_is_taken_once_a_day_and_keeps_its_id() {
    let mut usage = Usage::default();
    let now = 10 * DAY;
    let (id, counts) = usage.take_ping(now, || Some(ID.to_owned())).unwrap();
    assert_eq!((id.as_str(), counts), (ID, Counts::default()));
    assert_eq!(usage.last_ping, now);
    assert!(usage.take_ping(now + DAY - 1, || panic!("only one id")).is_none());
    let (again, _) = usage.take_ping(now + DAY, || panic!("the id is kept")).unwrap();
    assert_eq!(again, ID);
    // A clock set back doesn't stop pings for good.
    assert!(usage.take_ping(now, || None).is_some());
    // No id, no ping.
    assert!(Usage::default().take_ping(now, || None).is_none());
}

#[test]
fn counts_go_down_only_by_what_a_successful_ping_sent() {
    let directory = fresh_directory("sent");
    update_file(&directory, |u| u.add(Counts { bijoy: 30, phonetic: MAX_KEYS + 10 })).unwrap();
    let mut taken = None;
    update_file(&directory, |u| taken = u.take_ping(DAY * 5, || Some(ID.to_owned()))).unwrap();
    let (_, sent) = taken.unwrap();
    assert_eq!(sent, Counts { bijoy: 30, phonetic: MAX_KEYS });
    // Typed while the ping was on its way.
    update_file(&directory, |u| u.add(Counts { bijoy: 4, phonetic: 0 })).unwrap();
    // A failed ping changes nothing: the counts wait for the next day.
    assert_eq!(read(&directory).counts, Counts { bijoy: 34, phonetic: MAX_KEYS + 10 });
    // The server took it.
    update_file(&directory, |u| u.sent(sent)).unwrap();
    let usage = read(&directory);
    assert_eq!(usage.counts, Counts { bijoy: 4, phonetic: 10 });
    assert_eq!(usage.id.as_deref(), Some(ID));
    assert_eq!(usage.last_ping, DAY * 5);
}

#[test]
fn keys_are_counted_in_batches_and_dropped_while_the_setting_is_off() {
    let directory = fresh_directory("count");
    for _ in 0..FLUSH_EVERY - 1 {
        count_key(&directory, Layout::Phonetic);
    }
    assert!(!directory.join(FILE_NAME).exists(), "not written before a batch is full");
    count_key(&directory, Layout::Phonetic);
    assert_eq!(read(&directory).counts, Counts { bijoy: 0, phonetic: FLUSH_EVERY });

    count_key(&directory, Layout::Bijoy);
    count_key(&directory, Layout::Bijoy);
    flush(&directory, true);
    assert_eq!(read(&directory).counts, Counts { bijoy: 2, phonetic: FLUSH_EVERY });

    // Turned off: this process's counts are dropped, and the file's are forgotten.
    count_key(&directory, Layout::Bijoy);
    flush(&directory, false);
    assert_eq!(read(&directory).counts, Counts { bijoy: 2, phonetic: FLUSH_EVERY });
    forget_counts(&directory);
    assert_eq!(read(&directory).counts, Counts::default());
    flush(&directory, true);
    assert_eq!(read(&directory).counts, Counts::default(), "the dropped key stays dropped");
}

#[test]
fn the_file_holds_only_the_id_the_time_and_two_counts() {
    let directory = fresh_directory("file");
    update_file(&directory, |u| {
        u.id = Some(ID.to_owned());
        u.last_ping = 99;
        u.add(Counts { bijoy: 1, phonetic: 2 });
    })
    .unwrap();
    let value: Value = serde_json::from_slice(&fs::read(directory.join(FILE_NAME)).unwrap()).unwrap();
    let mut keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["bijoyKeys", "id", "lastPing", "phoneticKeys"]);
    // Missing or unreadable is a fresh start.
    assert_eq!(Usage::parse(b"not json"), Usage::default());
}
