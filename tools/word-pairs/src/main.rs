//! Counts how often each dictionary word occurs, and how often one follows another, in a Bangla
//! text corpus. The counts become the bundled word-pair table for ranking by the previous word and
//! next-word suggestions (features 1 and 4 in docs/smart-typing-plan.md). See README.md.
//!
//! ```text
//! word-pairs <source-words.txt> <out-dir> [min-count] < text
//! ```
//!
//! Text comes in on stdin, a line at a time. Only words in the dictionary list count; a pair is
//! two of them with only spaces between (as the keyboard learns pairs: `learning.rs`), so
//! punctuation, digits, English and words the dictionary lacks (names, typos) break a pair.
//! Writes `words.tsv` (word, count) and `pairs.tsv` (word, next word, count; at least min-count,
//! 5 by default), most frequent first.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufWriter, Write};
use std::path::Path;

/// Distinct pairs kept in memory before the rarest are dropped (about 16 bytes each).
const MAX_PAIRS: usize = 120_000_000;

/// The dictionary's spelling: \u{09DF}, \u{09DC}, ঢ় precomposed, no joiners.
fn normalize(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for ch in word.chars() {
        match ch {
            '\u{200C}' | '\u{200D}' => {}
            '\u{09BC}' => match out.pop() {
                Some('য') => out.push('\u{09DF}'),
                Some('ড') => out.push('\u{09DC}'),
                Some('ঢ') => out.push('\u{09DD}'),
                Some(other) => {
                    out.push(other);
                    out.push(ch);
                }
                None => out.push(ch),
            },
            _ => out.push(ch),
        }
    }
    out
}

/// A letter or sign of a Bangla word: the Bengali block without its digits and currency signs.
fn is_letter(ch: char) -> bool {
    matches!(ch, '\u{0980}'..='\u{09E5}' | '\u{09F0}'..='\u{09F1}' | '\u{09FC}' | '\u{09FE}' | '\u{200C}' | '\u{200D}')
}

/// What is trimmed off a word's ends: not letters of any script, not digits.
fn is_punctuation(ch: char) -> bool {
    !is_letter(ch) && !ch.is_alphanumeric()
}

struct Counts {
    ids: HashMap<String, u32>,
    words: Vec<String>,
    unigrams: Vec<u64>,
    pairs: HashMap<u64, u32>,
    /// Pairs seen fewer times than this were dropped to save memory: a count can be short by this.
    dropped_below: u32,
    tokens: u64,
}

impl Counts {
    fn line(&mut self, line: &str) {
        let mut previous: Option<u32> = None;
        for token in line.split_whitespace() {
            let core = token.trim_matches(is_punctuation);
            let start = token.len() - token.trim_start_matches(is_punctuation).len();
            if start > 0 {
                // Punctuation before the word: no pair across it.
                previous = None;
            }
            let id = if !core.is_empty() && core.chars().all(is_letter) {
                self.tokens += 1;
                self.ids.get(normalize(core).as_str()).copied()
            } else {
                None
            };
            if let Some(id) = id {
                self.unigrams[id as usize] += 1;
                if let Some(p) = previous {
                    *self.pairs.entry((u64::from(p) << 32) | u64::from(id)).or_insert(0) += 1;
                }
            }
            // Punctuation after the word ends the run too.
            let ends_clean = !core.is_empty() && token.ends_with(core);
            previous = if ends_clean { id } else { None };
        }
        if self.pairs.len() > MAX_PAIRS {
            self.prune();
        }
    }

    fn prune(&mut self) {
        while self.pairs.len() > MAX_PAIRS / 2 {
            self.dropped_below = (self.dropped_below * 2).max(2);
            let floor = self.dropped_below;
            self.pairs.retain(|_, count| *count >= floor);
            eprintln!("pruned pairs below {floor}: {} left", self.pairs.len());
        }
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: word-pairs <source-words.txt> <out-dir> [min-count] < text");
        std::process::exit(2);
    }
    let min_count: u32 = args.get(3).map_or(5, |n| n.parse().expect("min-count"));
    let words: Vec<String> = std::fs::read_to_string(&args[1])?
        .split_whitespace()
        .filter(|w| w.chars().all(is_letter))
        .map(normalize)
        .collect();
    let mut ids = HashMap::new();
    let mut unique = Vec::new();
    for word in words {
        if !ids.contains_key(&word) {
            ids.insert(word.clone(), unique.len() as u32);
            unique.push(word);
        }
    }
    eprintln!("{} dictionary words", unique.len());
    let mut counts = Counts {
        ids,
        unigrams: vec![0; unique.len()],
        words: unique,
        pairs: HashMap::new(),
        dropped_below: 0,
        tokens: 0,
    };

    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut line = Vec::new();
    let mut bytes: u64 = 0;
    let mut next_report: u64 = 1 << 30;
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        bytes += line.len() as u64;
        counts.line(&String::from_utf8_lossy(&line));
        if bytes >= next_report {
            eprintln!("{} GB read, {} pairs", bytes >> 30, counts.pairs.len());
            next_report += 1 << 30;
        }
    }

    let out = Path::new(&args[2]);
    std::fs::create_dir_all(out)?;
    let mut words: Vec<(u64, &str)> =
        counts.unigrams.iter().zip(&counts.words).filter(|(c, _)| **c > 0).map(|(c, w)| (*c, w.as_str())).collect();
    words.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    let mut file = BufWriter::new(File::create(out.join("words.tsv"))?);
    for (count, word) in &words {
        writeln!(file, "{word}\t{count}")?;
    }
    file.flush()?;

    let mut pairs: Vec<(u32, u64)> = counts.pairs.iter().filter(|(_, c)| **c >= min_count).map(|(k, c)| (*c, *k)).collect();
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut file = BufWriter::new(File::create(out.join("pairs.tsv"))?);
    for (count, key) in &pairs {
        let first = &counts.words[(key >> 32) as usize];
        let second = &counts.words[(key & 0xFFFF_FFFF) as usize];
        writeln!(file, "{first}\t{second}\t{count}")?;
    }
    file.flush()?;
    eprintln!(
        "{} GB, {} Bangla words, {} distinct words, {} pairs of {min_count}+ (counts may be short by up to {})",
        bytes >> 30,
        counts.tokens,
        words.len(),
        pairs.len(),
        counts.dropped_below.saturating_sub(1)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(words: &[&str]) -> Counts {
        let ids = words.iter().enumerate().map(|(i, w)| (w.to_string(), i as u32)).collect();
        Counts {
            ids,
            words: words.iter().map(|w| w.to_string()).collect(),
            unigrams: vec![0; words.len()],
            pairs: HashMap::new(),
            dropped_below: 0,
            tokens: 0,
        }
    }

    fn pair(c: &Counts, a: u32, b: u32) -> u32 {
        c.pairs.get(&((u64::from(a) << 32) | u64::from(b))).copied().unwrap_or(0)
    }

    #[test]
    fn pairs_need_only_spaces_between() {
        let mut c = counts(&["আমি", "বই", "প\u{09DC}ি", "ভাত"]);
        c.line("আমি বই প\u{09DC}ি। ভাত, বই   প\u{09DC}ি রাফসান বই");
        assert_eq!(pair(&c, 0, 1), 1); // আমি বই
        assert_eq!(pair(&c, 1, 2), 2); // বই প\u{09DC}ি, twice
        assert_eq!(pair(&c, 2, 3), 0); // প\u{09DC}ি। ভাত
        assert_eq!(pair(&c, 3, 1), 0); // ভাত, বই
        assert_eq!(c.pairs.len(), 2); // রাফসান isn't a dictionary word
        assert_eq!(c.unigrams, vec![1, 3, 2, 1]);
    }

    #[test]
    fn spellings_are_made_the_dictionary_s() {
        let mut c = counts(&["বই", "প\u{09DC}ি"]);
        c.line("বই প\u{09A1}\u{09BC}ি (বই) \"বই\" বই২ বইx");
        assert_eq!(pair(&c, 0, 1), 1);
        assert_eq!(c.unigrams, vec![3, 1]);
        assert_eq!(normalize("ক\u{200C}\u{09AF}\u{09BC}"), "ক\u{09DF}");
    }
}
