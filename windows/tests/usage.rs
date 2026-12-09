//! Usage statistics: the same rules as macOS and Linux (docs/usage-stats-plan.md, গ and ছ). No key
//! is counted: the ping has six fields, the install signal six, and the file says only yes or no
//! about use.

use std::fs;
use std::path::PathBuf;

use nukta_bangla::settings::Layout;
use nukta_bangla::update::DAY;
use nukta_bangla::usage::{
    arch_name, decide_upgrade, earlier_install, install_json, is_uuid_v4, mark_used, ping_json, saved_id, uninstall_json,
    update_file, uuid_from, Usage, FILE_NAME,
};
use serde_json::Value;

fn fresh_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("nukta-windows-usage-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn file_keys(directory: &PathBuf) -> Vec<String> {
    let value: Value = serde_json::from_slice(&fs::read(directory.join(FILE_NAME)).unwrap()).unwrap();
    let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort_unstable();
    keys
}

const ID: &str = "6f1c2b9e-0a4d-4c3b-9e8f-1a2b3c4d5e6f";

#[test]
fn the_ping_has_exactly_the_servers_six_fields() {
    let ping = ping_json(ID, "1.0.6", "10.0.26100", "x86_64", Layout::Bijoy);
    let object = ping.as_object().unwrap();
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["arch", "id", "layout", "os", "platform", "version"]);
    assert_eq!(ping["id"], ID);
    assert_eq!(ping["platform"], "windows");
    assert_eq!(ping["version"], "1.0.6");
    assert_eq!(ping["os"], "10.0.26100");
    assert_eq!(ping["arch"], "x86_64");
    assert_eq!(ping["layout"], "bijoy");
    let phonetic = ping_json(ID, "1.0.6", "10.0.26100", "arm64", Layout::Phonetic);
    assert_eq!(phonetic["layout"], "phonetic");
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
    let mut usage = Usage { used: true, ..Usage::default() };
    let now = 10 * DAY;
    assert_eq!(usage.take_ping(now, || Some(ID.to_owned())).as_deref(), Some(ID));
    assert_eq!(usage.last_ping, now);
    usage.used = true;
    assert!(usage.take_ping(now + DAY - 1, || panic!("only one id")).is_none());
    assert_eq!(usage.take_ping(now + DAY, || panic!("the id is kept")).as_deref(), Some(ID));
    // A clock set back doesn't stop pings for good.
    usage.used = true;
    assert!(usage.take_ping(now, || None).is_some());
    // No id, no ping.
    assert!(Usage { used: true, ..Usage::default() }.take_ping(now, || None).is_none());
}

#[test]
fn no_ping_on_days_the_keyboard_was_not_used() {
    let mut usage = Usage { id: Some(ID.to_owned()), ..Usage::default() };
    let now = 10 * DAY;
    assert!(usage.take_ping(now, || panic!("has an id")).is_none());
    assert_eq!(usage.last_ping, 0, "not tried: it goes as soon as the keyboard is used");
    usage.used = true;
    assert!(usage.take_ping(now, || panic!("has an id")).is_some());
    assert!(!usage.used, "the ping clears the flag");
}

#[test]
fn the_text_service_marks_a_day_used_once_and_only_a_yes() {
    let directory = fresh_directory("used");
    let day = 400 * DAY;
    mark_used(&directory, day + 10);
    assert_eq!(file_keys(&directory), ["lastPing", "used"]);
    // The bar pings and clears it; a key the same day in the same app doesn't mark it again.
    update_file(&directory, |u| {
        u.used = false;
        u.last_ping = day + 20;
    })
    .unwrap();
    mark_used(&directory, day + 30);
    assert!(!Usage::parse(&fs::read(directory.join(FILE_NAME)).unwrap()).used);
    // The next day it does.
    mark_used(&directory, day + DAY + 5);
    assert!(Usage::parse(&fs::read(directory.join(FILE_NAME)).unwrap()).used);
}

#[test]
fn the_install_signal_has_exactly_the_servers_six_fields() {
    let signal = install_json(ID, "1.0.6", "10.0.26100", "x86_64", true);
    let mut keys: Vec<&str> = signal.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["arch", "id", "os", "platform", "upgrade", "version"]);
    assert_eq!(signal["platform"], "windows");
    assert_eq!(signal["upgrade"], Value::Bool(true), "a JSON boolean: the server turns 0 or 1 away");
}

#[test]
fn the_install_signal_goes_until_it_reaches_the_server_saying_the_same() {
    let mut usage = Usage::default();
    assert_eq!(usage.take_install(|| true, || Some(ID.to_owned())), Some((ID.to_owned(), true)));
    // Failed: tried again with the same id and the same answer, though this version's own
    // settings are there by now.
    assert_eq!(usage.take_install(|| false, || panic!("the id is kept")), Some((ID.to_owned(), true)));
    usage.install_sent = true;
    assert_eq!(usage.take_install(|| false, || panic!("never again")), None);
    // It shares the ping's id.
    usage.used = true;
    assert_eq!(usage.take_ping(DAY, || panic!("has an id")).as_deref(), Some(ID));
}

#[test]
fn an_older_versions_files_make_it_an_update() {
    let directory = fresh_directory("earlier");
    fs::write(directory.join(".app-containers"), "").unwrap();
    fs::write(directory.join(FILE_NAME), "{}").unwrap();
    assert!(!earlier_install(&directory), "only this version's own files");
    decide_upgrade(&directory);
    assert_eq!(Usage::parse(&fs::read(directory.join(FILE_NAME)).unwrap()).upgrade, Some(false));
    // Decided once: settings written later don't change it.
    fs::write(directory.join("settings.json"), "{}").unwrap();
    assert!(earlier_install(&directory));
    decide_upgrade(&directory);
    assert_eq!(Usage::parse(&fs::read(directory.join(FILE_NAME)).unwrap()).upgrade, Some(false));
    assert!(!earlier_install(&directory.join("missing")));
}

#[test]
fn the_file_holds_only_the_id_and_the_time() {
    let directory = fresh_directory("file");
    update_file(&directory, |u| {
        u.id = Some(ID.to_owned());
        u.last_ping = 99;
    })
    .unwrap();
    assert_eq!(file_keys(&directory), ["id", "lastPing"]);
    // Missing or unreadable is a fresh start.
    assert_eq!(Usage::parse(b"not json"), Usage::default());
}

#[test]
fn key_counts_an_older_build_left_are_dropped() {
    let directory = fresh_directory("old");
    let old = format!(r#"{{"id": "{ID}", "lastPing": 5, "bijoyKeys": 1520, "phoneticKeys": 7}}"#);
    fs::write(directory.join(FILE_NAME), old).unwrap();
    // Reading it changes nothing it holds, but writes it back without the counts.
    let usage = update_file(&directory, |_| {}).unwrap();
    assert_eq!(usage, Usage { id: Some(ID.to_owned()), last_ping: 5, ..Usage::default() });
    assert_eq!(file_keys(&directory), ["id", "lastPing"]);
}

#[test]
fn the_uninstall_signal_has_only_the_id_platform_and_version() {
    let signal = uninstall_json(ID, "1.0.7");
    let mut keys: Vec<&str> = signal.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["id", "platform", "version"]);
    assert_eq!(signal["id"], ID);
    assert_eq!(signal["platform"], "windows");
    assert_eq!(signal["version"], "1.0.7");
}

#[test]
fn the_uninstall_signal_uses_the_saved_id_and_never_makes_one() {
    let directory = fresh_directory("uninstall");
    assert_eq!(saved_id(&directory), None);
    assert!(!directory.join(FILE_NAME).exists(), "reading must not make the file");
    fs::write(directory.join(FILE_NAME), format!(r#"{{"id":"{ID}","lastPing":5}}"#)).unwrap();
    assert_eq!(saved_id(&directory).as_deref(), Some(ID));
    fs::write(directory.join(FILE_NAME), r#"{"id":"not-a-uuid","lastPing":5}"#).unwrap();
    assert_eq!(saved_id(&directory), None);
}

#[test]
fn arch_is_the_computers_processor_as_the_server_names_it() {
    assert_eq!(arch_name(9), Some("x86_64"));
    assert_eq!(arch_name(12), Some("arm64"));
    // 32-bit Windows (PROCESSOR_ARCHITECTURE_INTEL): nothing is sent.
    assert_eq!(arch_name(0), None);
}
