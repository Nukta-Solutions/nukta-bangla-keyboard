//! কিবোর্ড যা শিখেছে: the dialog that shows what the keyboard has learned and lets the user forget a
//! word or everything, and export or import it all (`NuktaBanglaSettings.exe --learned`, opened by
//! দেখুন… in the settings). Its design is the second dialog in `windows/design/settings-preview.html`.
//!
//! The rules and the files live in riti-bridge (`nukta_riti::learning`); this is only the window.
//! Everything stays on this computer; the export file goes only where the user saves it.

use std::path::PathBuf;

use nukta_bangla::gfx::{Align, Color, Icon, Rect, Style};
use nukta_bangla::update;
use nukta_bangla::win;
use nukta_riti::learning::{self, Learning, Summary, Word};
use nukta_riti::shortcuts::Shortcuts;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
    OPENFILENAMEW,
};

use super::{card, refresh, with_app, Action, Ctx, BORDER, BOX, DIM, FAINT, INK, ORANGE, PAD};

pub(super) const WIDTH: f32 = 480.0;

const ROW_HEIGHT: f32 = 36.0;
const WARN: Color = Color(0xF0A24E, 1.0);
const X: Icon = Icon { view: 24.0, paths: &["M18 6 6 18", "m6 6 12 12"] };
/// The export file's suggested name.
const FILE_NAME: &str = "nukta-bangla-backup.json";

/// The dialog's state, kept in the settings program's `App`.
pub(super) struct State {
    directory: PathBuf,
    words: Vec<Word>,
    summary: Summary,
    /// What the last button did, or what it asks.
    message: Option<String>,
    /// সব ভুলে যাও was pressed once: pressing it again forgets.
    confirm_forget: bool,
    /// After an import: shortcuts whose code is here and in the file with different texts
    /// (code, here, in the file).
    conflicts: Vec<(String, String, String)>,
}

impl State {
    pub(super) fn new() -> State {
        let mut state = State {
            directory: win::data_directory(),
            words: Vec::new(),
            summary: Summary::default(),
            message: None,
            confirm_forget: false,
            conflicts: Vec::new(),
        };
        state.reload();
        state
    }

    fn reload(&mut self) {
        self.words = Learning::new(&self.directory).words();
        self.summary = learning::summary(&self.directory);
    }
}

/// How many new words have been learned, for the settings card.
pub(super) fn learned_count() -> usize {
    Learning::new(&win::data_directory()).words().iter().filter(|w| w.learned()).count()
}

fn bangla(n: usize) -> String {
    update::bangla_digits(&n.to_string())
}

// MARK: Drawing

pub(super) fn draw(ctx: &mut Ctx, state: &State) -> f32 {
    let width = WIDTH - 2.0 * PAD;
    let mut y = 22.0;
    ctx.text("কিবোর্ড যা শিখেছে", Rect::new(PAD, y - 2.0, width, 30.0), Style::new(19.0).weight(700), INK);
    y += 32.0;
    let lead = "সব কিছু এই কম্পিউটারেই থাকে, বাইরে কিছু যায় না। এক্সপোর্টের ফাইল দিয়ে অন্য কম্পিউটারে বা মোবাইলে সব নিয়ে যাওয়া যায়।";
    let style = Style::new(12.5).wrap();
    let height = ctx.height(lead, style, width);
    ctx.text(lead, Rect::new(PAD, y, width, height), style, DIM);
    y += height + 14.0;

    // The counts, as chips that wrap.
    let s = state.summary;
    let mut x = PAD;
    for (n, label) in [
        (s.learned, "নতুন শব্দ"),
        (s.learning, "শিখছে"),
        // No word pairs: they aren't counted until features 1 and 4 (docs/smart-typing-plan.md).
        (s.picks, "বাছাই মনে রাখা"),
        (s.shortcuts, "শর্টকাট"),
    ] {
        let number = bangla(n);
        let number_width = ctx.gfx.text_width(&number, Style::new(16.0).weight(600));
        let label_width = ctx.gfx.text_width(label, Style::new(12.5));
        let chip_width = 12.0 + number_width + 5.0 + label_width + 12.0;
        if x + chip_width > PAD + width {
            x = PAD;
            y += 34.0 + 8.0;
        }
        let chip = Rect::new(x, y, chip_width, 34.0);
        ctx.fill(chip, 8.0, BOX);
        ctx.outline(chip, 8.0, BORDER);
        ctx.text(&number, Rect::new(x + 12.0, y, number_width + 2.0, 34.0), Style::new(16.0).weight(600), INK);
        ctx.text(label, Rect::new(x + 12.0 + number_width + 5.0, y, label_width + 2.0, 34.0), Style::new(12.5), DIM);
        x += chip_width + 8.0;
    }
    y += 34.0 + 16.0;

    // The new words.
    ctx.text("নতুন শব্দ", Rect::new(PAD, y, width, 18.0), Style::new(12.0).weight(600), ORANGE);
    y += 18.0 + 8.0;
    if state.words.is_empty() {
        let empty = "এখনো কোনো নতুন শব্দ শেখেনি।\nঅভিধানে নেই এমন একটা শব্দ (যেমন একটা নাম) দুবার লিখে দেখুন।";
        let style = Style::new(13.0).align(Align::Center).wrap();
        let text_height = ctx.height(empty, style, width - 28.0);
        let height = text_height + 36.0;
        card(ctx, PAD, y, width, height);
        ctx.text(empty, Rect::new(PAD + 14.0, y + 18.0, width - 28.0, text_height), style, DIM);
        y += height;
    } else {
        let height = state.words.len() as f32 * ROW_HEIGHT;
        card(ctx, PAD, y, width, height);
        for (index, word) in state.words.iter().enumerate() {
            let row = Rect::new(PAD, y + index as f32 * ROW_HEIGHT, width, ROW_HEIGHT);
            if index > 0 {
                ctx.fill(Rect::new(row.left + 1.0, row.top, width - 2.0, 1.0), 0.0, BORDER);
            }
            let x_rect = Rect::new(row.right - 6.0 - 26.0, row.top + 5.0, 26.0, 26.0);
            let x_hovered = ctx.hit(x_rect, Action::ForgetLearned(index));
            if x_hovered {
                ctx.fill(row.inset(1.0), 9.0, BOX);
            }
            let count = if word.learned() { format!("{} বার", bangla(word.count as usize)) } else { "আরও ১ বার".to_owned() };
            let count_left = x_rect.left - 8.0 - 74.0;
            let roman_left = count_left - 8.0 - 110.0;
            ctx.text(&word.word, Rect::new(row.left + 12.0, row.top, roman_left - row.left - 20.0, ROW_HEIGHT), Style::new(14.0), INK);
            ctx.text(&word.roman, Rect::new(roman_left, row.top, 110.0, ROW_HEIGHT), Style::new(12.5), DIM);
            ctx.text(&count, Rect::new(count_left, row.top, 74.0, ROW_HEIGHT), Style::new(12.0).align(Align::Right),
                     if word.learned() { DIM } else { ORANGE });
            ctx.icon(&X, x_rect.left + 6.0, x_rect.top + 6.0, 14.0, if x_hovered { INK } else { DIM });
        }
        y += height;
    }
    y += 12.0;
    let hint = "লেখার সময় সাজেশন তালিকায় শব্দটা বাছাই করে Shift+Delete চাপলেও কিবোর্ড সেটা ভুলে যায়।";
    let height = ctx.height(hint, style, width);
    ctx.text(hint, Rect::new(PAD, y, width, height), style, DIM);
    y += height;

    // What the last button did, and the choice an import may ask for.
    if let Some(message) = &state.message {
        y += 12.0;
        let height = ctx.height(message, style, width);
        ctx.text(message, Rect::new(PAD, y, width, height), style, WARN);
        y += height;
        if !state.conflicts.is_empty() {
            y += 8.0;
            let mut x = PAD;
            for (label, action) in [("এখানেরগুলো রাখুন", Action::KeepMyShortcuts), ("ফাইলেরগুলো নিন", Action::TakeFileShortcuts)] {
                let button_width = ctx.gfx.text_width(label, Style::new(13.0)) + 28.0;
                ctx.button(Rect::new(x, y, button_width, 30.0), label, action, true);
                x += button_width + 8.0;
            }
            y += 30.0;
        }
    }
    y += 16.0;

    // এক্সপোর্ট, ইমপোর্ট on the left; সব ভুলে যাও on the right.
    let mut x = PAD;
    for (label, action) in [("এক্সপোর্ট…", Action::ExportLearned), ("ইমপোর্ট…", Action::ImportLearned)] {
        let button_width = ctx.gfx.text_width(label, Style::new(13.0)) + 28.0;
        ctx.button(Rect::new(x, y, button_width, 34.0), label, action, true);
        x += button_width + 8.0;
    }
    let forget = if state.confirm_forget { "নিশ্চিত? আবার চাপুন" } else { "সব ভুলে যাও" };
    let forget_width = ctx.gfx.text_width(forget, Style::new(13.0)) + 28.0;
    ctx.button(Rect::new(WIDTH - PAD - forget_width, y, forget_width, 34.0), forget, Action::ForgetAll, true);
    y += 34.0 + 14.0;
    let foot = "শর্টকাট এখানে মোছে না, সেগুলো \"নিজের শর্টকাট\" থেকে মুছতে হয়।";
    ctx.text(foot, Rect::new(0.0, y, WIDTH, 18.0), Style::new(12.0).align(Align::Center), FAINT);
    y + 18.0 + 18.0
}

// MARK: Changes

/// Runs `change` on the dialog's state, then shows it again.
fn change(change: impl FnOnce(&mut State)) {
    with_app(|app| {
        if let Some(state) = app.learned.as_mut() {
            change(state);
        }
    });
    refresh();
}

/// The × on a row.
pub(super) fn forget_word(index: usize) {
    change(|state| {
        if let Some(word) = state.words.get(index) {
            Learning::new(&state.directory).forget(&word.word);
            state.message = Some(format!("«{}» ভুলে গেছে, আর সাজেশনে আসবে না।", word.word));
        }
        state.confirm_forget = false;
        state.reload();
    });
}

/// সব ভুলে যাও: asks once, then forgets everything but the shortcuts.
pub(super) fn forget_all() {
    change(|state| {
        state.conflicts.clear();
        if !state.confirm_forget {
            state.confirm_forget = true;
            state.message = Some("নতুন শব্দ আর মনে রাখা বাছাই সব মুছে যাবে। শর্টকাট থাকবে।".to_owned());
            return;
        }
        state.confirm_forget = false;
        state.message = Some(if learning::clear(&state.directory) {
            "সব ভুলে গেছে। শর্টকাটগুলো আছে।".to_owned()
        } else {
            "সব মোছা গেল না। আবার চেষ্টা করুন।".to_owned()
        });
        state.reload();
    });
}

/// এক্সপোর্ট…: everything in one file, where the user chooses.
pub(super) fn export(window: HWND) {
    let Some(path) = file_dialog(window, true) else { return };
    change(|state| {
        state.confirm_forget = false;
        state.conflicts.clear();
        let text = learning::export(&state.directory);
        state.message = Some(match std::fs::write(&path, text) {
            Ok(()) => format!("{} সেভ হয়েছে। এটা দিয়ে অন্য কম্পিউটারে ইমপোর্ট করা যাবে।", file_name(&path)),
            Err(_) => "ফাইলটা সেভ করা গেল না।".to_owned(),
        });
    });
}

/// ইমপোর্ট…: merges an export file with what is here.
pub(super) fn import(window: HWND) {
    let Some(path) = file_dialog(window, false) else { return };
    change(|state| {
        state.confirm_forget = false;
        state.conflicts.clear();
        let Ok(text) = std::fs::read_to_string(&path) else {
            state.message = Some("ফাইলটা পড়া গেল না।".to_owned());
            return;
        };
        match learning::import(&state.directory, &text) {
            Err(_) => state.message = Some("এটা নুকতা বাংলার এক্সপোর্ট ফাইল নয়।".to_owned()),
            Ok(report) => {
                let mut message = format!(
                    "ইমপোর্ট হয়েছে, আগের শেখার সঙ্গে মিলে গেছে: {}টা শব্দ, {}টা বাছাই, {}টা নতুন শর্টকাট।",
                    bangla(report.words), bangla(report.picks), bangla(report.shortcuts)
                );
                if !report.conflicts.is_empty() {
                    let list: Vec<String> = report
                        .conflicts
                        .iter()
                        .map(|(code, here, file)| format!("{code} (এখানে «{here}», ফাইলে «{file}»)"))
                        .collect();
                    message += &format!(
                        "\n{}টা শর্টকাটের কোড দুই জায়গাতেই আছে, লেখা আলাদা: {}। কোনগুলো রাখবেন?",
                        bangla(report.conflicts.len()), list.join(", ")
                    );
                }
                state.message = Some(message);
                state.conflicts = report.conflicts;
            }
        }
        state.reload();
    });
}

/// The answer to an import's question: `take_file` puts the file's texts in.
pub(super) fn resolve(take_file: bool) {
    change(|state| {
        if take_file {
            let mut shortcuts = Shortcuts::new(&state.directory);
            for (code, _, file) in &state.conflicts {
                let _ = shortcuts.set(code, file);
            }
        }
        state.conflicts.clear();
        state.message = Some(if take_file { "ফাইলের শর্টকাটগুলো নেওয়া হয়েছে।" } else { "এখানের শর্টকাটগুলো রাখা হয়েছে।" }.to_owned());
        state.reload();
    });
}

/// The learned data changed elsewhere (typing in an app, the shortcuts dialog): shown again.
pub(super) fn reload_if_changed() -> bool {
    with_app(|app| {
        let state = app.learned.as_mut()?;
        let (words, summary) = (state.words.clone(), state.summary);
        state.reload();
        Some(words != state.words || summary != state.summary)
    })
    .flatten()
    .unwrap_or(false)
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Windows' own Save or Open dialog for a .json file; None if the user cancelled.
fn file_dialog(window: HWND, save: bool) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 1024];
    if save {
        for (slot, unit) in buffer.iter_mut().zip(FILE_NAME.encode_utf16()) {
            *slot = unit;
        }
    }
    let filter: Vec<u16> = "নুকতা বাংলার এক্সপোর্ট (*.json)\0*.json\0সব ফাইল\0*.*\0\0".encode_utf16().collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: window,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrDefExt: w!("json"),
        Flags: if save { OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR } else { OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR },
        ..Default::default()
    };
    let chosen = unsafe { if save { GetSaveFileNameW(&mut dialog) } else { GetOpenFileNameW(&mut dialog) } };
    if !chosen.as_bool() {
        return None;
    }
    let length = buffer.iter().position(|&u| u == 0).unwrap_or(buffer.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
}
