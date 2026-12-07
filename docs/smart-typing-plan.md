# Smart phonetic typing: plan

Decided on 2026-11-23: these features will be built. No code yet. They will live in the shared phonetic
engine, so the same features reach macOS, Windows, Linux and the future mobile keyboard.

## Features

| # | Feature | Setting | Status |
|---|---|---|---|
| 1 | Rank suggestions by the previous word (`বই pore` → পড়ে, `জামা pore` → পরে) | none, always on | new |
| 2 | Learn new words: a word not in the dictionary, committed twice, becomes a suggestion; can be removed | none (plus a "forget what it learned" button) | new |
| 3 | Spelling tolerance: improve what exists, add typos | none | improvement |
| 4 | Next-word suggestions after a word is committed | on/off: on for mobile, off for desktop by default | new |
| 5 | Own shortcuts (`asw` → আসসালামু আলাইকুম) | a list in settings | new |
| 6 | Control over learned data: delete, export, import | buttons in settings | new |

Put off on 2026-11-30: 1 and 4 (and with them the word-pair switch in 6), until the mobile keyboard, where
next-word suggestions matter most; on a desktop the pick memory already covers most of 1. Meanwhile no pairs
are counted (`word_pairs` defaults to off on every platform) and the switch isn't shown. Ready for later:
the counter in `tools/word-pairs`, and 7 GB of IndicCorp in `C:/Users/aimas/nukta-corpus` (download.sh resumes).

Dropped on 2026-11-23: grammar and standard-spelling suggestions (প্রমিত বানান, e.g. দিবে → দেবে). Not to be built.

### 1. Rank by the previous word
- Score = how common the word is + how often it follows the previous word (from a bundled table of word pairs)
  + the user's own pairs (learned as they type).
- The pair table is built from a Bangla text corpus and bundled in the program (a few MB). The corpus and its
  licence are still to be chosen.

### 2. Learn new words
- A transliterated word that isn't in the dictionary is counted on each commit; at 2 commits it becomes a
  suggestion. The user's word pairs (for 1 and 4) are learned too.
- A learned word can be removed (for example Shift+Del on the candidate). There's also a "forget what it
  learned" button.
- Stored in a new file next to the existing pick memory, in the same data directory, with the same format
  on every platform so a copied directory works anywhere. Nothing leaves the device.
  - Windows `%APPDATA%\Nukta Bangla`, macOS `~/Library/Application Support/Nukta Bangla`,
    Linux `~/.local/share/nukta-bangla`, mobile: the app's private storage.

- Built (2026-11-29), engine and typing on all three platforms: `riti-bridge/src/learning.rs` (`learned.json`:
  new words and word pairs; summary, forget everything, export, import) and `picks.rs` (the pick memory, once,
  for every platform; same file as before). New words are learned in phonetic-first only (the plain
  transliteration is known there), offered second as completions (`raf` → রাফসান); Shift+Delete (⇧⌦ on a Mac)
  on one forgets it. Pairs are counted across a space only. Settings (approved preview in
  `windows/design/settings-preview.html`): built on Windows (card + `NuktaBanglaSettings.exe --learned`,
  `windows/src/bin/settings/learned.rs`). macOS and Linux (2026-11-30, not yet run on those systems): a settings
  card with দেখুন… and `LearnedWindow.swift` on macOS; on Linux a "কিবোর্ড যা শিখেছে…" menu item opening a GTK
  dialog (`learned_dialog.py`). With 1 and 4 put off, no platform shows the word-pair count.

### 3. Spelling tolerance (improvement, no new setting)
- Already there: the dictionary search (upodesh, used by riti) matches every reading of each roman letter:
  ি/ী, ু/ূ, ন/ণ, শ/ষ/স, জ/য, র/ড়/ঢ়. Smart mode selects that word, and phonetic-first mode keeps it one key away.
- To add: typos in the roman text (one letter missing, extra or swapped: `bnagla` → বাংলা), ranked below
  exact matches, and better ordering of spelling-matched words.
- Built (2026-11-29): `riti-bridge/src/typos.rs` (`corrections`, C `nukta_typo_corrections`). Only when the
  typed text spells no dictionary word, and isn't a word in progress (one more vowel makes a word: `bangl`).
  It tries one slip of the fingers on the roman text: two letters swapped, one too many, a neighbouring
  QWERTY key, or one left out (not before the first letter); each spelling is looked up in the dictionary,
  and the words are ranked by edit distance to what the typed text transliterates to (at most 3), at most 2.
  Words of 4 to 20 letters; about 5–15 ms a word in a release build.
  In the list they come after the learned completions and are never selected by themselves (a name or a
  new word must stay as typed, in smart mode too); a correction picked once in phonetic-first is selected
  next time (the pick memory). Wired into all three composers (Windows tested; Linux tests run on
  Windows with the DLL; Swift never compiled). Not done: better ordering of spelling-matched words
  (needs word frequencies, which upodesh doesn't have).

### 4. Next-word suggestions
- Uses the same pair table and user pairs as 1. Tap or a number key inserts the word.

### 5. Own shortcuts
- The user adds pairs in settings: a roman code and the text it stands for (any length, more than one word,
  punctuation allowed).
- When the typed roman text equals a code, the expansion is the first suggestion and the normal transliteration
  is the second, so the plain word is one key away. A code that is only the start of what's typed shows nothing.
- Adding a code that is also a dictionary word (e.g. `ami`) shows a warning.
- Codes are 2–12 English letters, no digits (while a word is typed, 1–9 pick from the list); any case.
- Stored in `shortcuts.json` in the data directory (code → text), apart from what is learned, so wiping the
  learned data keeps them; export/import (6) carries both.
- Built (2026-11-25): the engine in `riti-bridge/src/shortcuts.rs` (with C functions for macOS and Linux), the
  Windows list, and the Windows settings: a card with সাজান…, which opens the shortcuts dialog
  (`NuktaBanglaSettings.exe --shortcuts`, `windows/src/bin/settings/shortcuts.rs`). The code box is marked
  English-only and the text service leaves its keys alone (`win::mark_latin_only`). macOS and Linux (2026-11-25, not yet built on
  those systems): the same list (`Sources/NuktaPhonetic/Shortcuts.swift`, `linux/nukta_bangla/shortcuts.py`),
  a settings card with সাজান… and a window on macOS (`ShortcutsWindow.swift`; the code box lets only English
  keyboards in, the text box also takes English letters and turns them into Bangla), and on Linux a
  "নিজের শর্টকাট…" menu item opening a GTK dialog (`shortcuts_dialog.py`; the code box is a password box that
  shows its text, and the engines leave password boxes alone).

### 6. Control over learned data
- Settings show what has been learned: the number of learned words, word pairs, picks and shortcuts.
- Delete: one item (Shift+Del on a candidate, or from a list in settings) or everything at once
  ("forget what it learned"). Shortcuts are deleted separately, so wiping what it learned doesn't lose them.
- Export: one file the user saves wherever they choose, holding learned words, word pairs, picks (the existing
  pick memory and riti's selections) and shortcuts, with a format version. The same file works on every platform,
  including mobile.
- Import: merges into what's there (counts are added, shortcuts with the same code ask which to keep).
- Nothing leaves the device: no sync and no network. The exported file goes only where the user puts it.
- Word-pair counting has a switch (decided 2026-11-29, changed 2026-11-30), on by default, in the learned-data
  dialog: "পরপর লেখা শব্দ দেখে সাজেশন". Off, the pairs neither count nor suggest (ranking by the previous word
  and next-word suggestions, 1 and 4, from the user's pairs), and nothing is deleted: on again, it works as
  before. Deleting them is "সব ভুলে যাও" only (no separate button: the user found two delete buttons
  confusing). New words are still learned. Option `word_pairs` / `wordPairs` in all three composers;
  settings key `wordPairs` on Windows. UI: preview waiting for approval.

## Word-pair corpus for 1 and 4 (researched 2026-11-29, decided 2026-11-30)
- Decided: FineWeb-2 and IndicCorp v2, no Wikipedia. Counted by `tools/word-pairs` (README there) on a
  build machine; only dictionary words, pairs with only spaces between. The corpus (about 40 GB) is
  downloaded once there, never by the keyboard: only the packed table ships. Still to do: blocklist,
  packing format, attribution line.
- Recommended: FineWeb-2 `ben_Beng` (HuggingFaceFW/fineweb-2, ODC-By 1.0, about 6.2B words of web text,
  plus Common Crawl's terms of use) for everyday Bangla, with IndicCorp v2 `bn` (ai4bharat/IndicCorpV2, CC0,
  mostly news) for formal text. No non-commercial or share-alike clause, no sign-up. The table we ship
  would be ODC-By / CC BY 4.0, with an attribution line in About.
- Optional: Sangraha "verified" (CC BY 4.0); never its "synthetic" part (machine-translated). Bangla Wikipedia
  only as a separate CC BY-SA 4.0 data file (share-alike on derived counts is legally unclear).
- Avoid: OSCAR (access suspended), CulturaX (click-through terms), Leipzig (licence unclear).
- No ready-made Bangla bigram table with a clear licence exists: we compute our own, Bengali script only,
  drop rare pairs (below 5–10) and pairs with digits, and filter offensive pairs with a blocklist.

## Architecture
- All logic lives in our own MIT code in `riti-bridge` (not in riti's MPL files, where possible), behind the
  existing FFI, so every platform layer (Swift, Rust/TSF, Python/IBus, mobile) only shows the results.
- The dictionary is already bundled: upodesh, about 159k words. New bundled data: the word-pair table.
- No network: everything runs on the device.

## Prototype
https://claude.ai/artifact/R7ZBAbneACCuF759wN6XVo (private; a small sample dictionary). Its grammar card (৫) was
made before grammar was dropped; it isn't part of the plan.
