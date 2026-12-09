//! Phonetic-first's memory: for a typed word, the list entry the user picked instead of the plain
//! transliteration, so it is selected next time.
//!
//! It lives in the shared engine now (`riti-bridge/src/picks.rs`), with the same file and format as
//! before (`phonetic-first-picks.json`); macOS and Linux use the same code. This keeps the names the
//! composer uses.

pub use nukta_riti::picks::{affixes, trim, Picks as PickMemory, FILE_NAME};
