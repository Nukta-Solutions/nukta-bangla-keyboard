//! The small JSON files the engine keeps in the data directory, which several processes share: on
//! Windows every app loads its own copy of the input method, and on Linux the dialogs are processes
//! of their own. A change re-reads the file first and writes the merged result; a lookup re-reads it
//! when another process has written it since.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

pub(crate) struct JsonFile {
    path: PathBuf,
    /// The file as of our last read or write: see `stamp`.
    seen: Option<(SystemTime, u64)>,
}

impl JsonFile {
    pub(crate) fn new(directory: &Path, name: &str) -> Self {
        JsonFile { path: directory.join(name), seen: None }
    }

    /// Changed by someone else since our last read or write (or never read).
    pub(crate) fn changed(&self) -> bool {
        self.seen.is_none() || stamp(&self.path) != self.seen
    }

    /// The file's JSON; None when it is missing or not JSON.
    pub(crate) fn read(&mut self) -> Option<Value> {
        self.seen = stamp(&self.path).or(Some((SystemTime::UNIX_EPOCH, 0)));
        serde_json::from_slice(&fs::read(&self.path).ok()?).ok()
    }

    /// Written to a temporary file and renamed over the old one, so a reader never sees half a file.
    pub(crate) fn write(&mut self, value: &Value) -> bool {
        let Ok(json) = serde_json::to_vec(value) else { return false };
        let temporary = self.path.with_extension(format!("json.{}.tmp", std::process::id()));
        let saved = fs::write(&temporary, json).is_ok() && fs::rename(&temporary, &self.path).is_ok();
        if !saved {
            let _ = fs::remove_file(&temporary);
        }
        self.seen = stamp(&self.path);
        saved
    }
}

/// When a file was last written, and its size: two writes in the same clock tick still differ in
/// size, nearly always.
pub(crate) fn stamp(file: &Path) -> Option<(SystemTime, u64)> {
    fs::metadata(file).and_then(|m| Ok((m.modified()?, m.len()))).ok()
}

/// A JSON object of strings as a map; anything else in it is left out.
pub(crate) fn string_map(value: Option<&Value>) -> std::collections::BTreeMap<String, String> {
    match value {
        Some(Value::Object(map)) => {
            map.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect()
        }
        _ => Default::default(),
    }
}
