//! বিজয় লেআউট and ফোনেটিক গাইড: two read-only windows that show how to type
//! (`NuktaBanglaSettings.exe --bijoy-layout`, `--phonetic-guide`), opened by the button under the
//! layout picker in the settings: বিজয় লেআউট দেখুন with বিজয় picked, ফোনেটিক গাইড দেখুন with
//! ফোনেটিক. Their design is the two modals in `windows/design/settings-preview.html`.
//!
//! The keyboard is `nukta_bangla::bijoy::keymap` drawn out; the phonetic examples were checked
//! against riti's own parser (okkhor): korrm → কর্ম, .` → a full stop, k,, → ক্‌. Keep the Mac
//! (`Sources/NuktaInputMethod/GuideWindow.swift`) and Linux (`linux/nukta_bangla/guide_dialog.py`)
//! copies in step.

use nukta_bangla::gfx::{Align, Color, Rect, Style};

use super::{card, Ctx, BORDER, BOX, DIM, FAINT, INK, ORANGE, PAD};

pub(super) const BIJOY_WIDTH: f32 = 812.0;
pub(super) const PHONETIC_WIDTH: f32 = 640.0;

/// A key: the letter on it, what it types alone, and with Shift. A kar or sign sits on a no-break
/// space (alone, DirectWrite would draw it on a coloured dotted circle). A width
/// of 0 is an ordinary key; more is a wide key (Tab, Shift…) that types nothing.
type Key = (&'static str, &'static str, &'static str, f32);

const ROWS: [&[Key]; 4] = [
    &[("`", "", "", 0.0), ("1", "১", "", 0.0), ("2", "২", "", 0.0), ("3", "৩", "", 0.0), ("4", "৪", "৳", 0.0),
      ("5", "৫", "", 0.0), ("6", "৬", "", 0.0), ("7", "৭", "\u{A0}ঁ", 0.0), ("8", "৮", "", 0.0), ("9", "৯", "", 0.0),
      ("0", "০", "", 0.0), ("-", "", "", 0.0), ("=", "", "", 0.0), ("Backspace", "", "", 1.0)],
    &[("Tab", "", "", 1.0), ("Q", "ঙ", "\u{A0}ং", 0.0), ("W", "য", "য়", 0.0), ("E", "ড", "ঢ", 0.0), ("R", "প", "ফ", 0.0),
      ("T", "ট", "ঠ", 0.0), ("Y", "চ", "ছ", 0.0), ("U", "জ", "ঝ", 0.0), ("I", "হ", "ঞ", 0.0), ("O", "গ", "ঘ", 0.0),
      ("P", "ড়", "ঢ়", 0.0), ("[", "", "", 0.0), ("]", "", "", 0.0), ("\\", "ৎ", "\u{A0}ঃ", 0.0)],
    &[("Caps", "", "", 1.0), ("A", "\u{A0}ৃ", "র্", 0.0), ("S", "\u{A0}ু", "\u{A0}ূ", 0.0), ("D", "\u{A0}ি", "\u{A0}ী", 0.0), ("F", "\u{A0}া", "অ", 0.0),
      ("G", "\u{A0}্", "।", 0.0), ("H", "ব", "ভ", 0.0), ("J", "ক", "খ", 0.0), ("K", "ত", "থ", 0.0), ("L", "দ", "ধ", 0.0),
      (";", "", "", 0.0), ("'", "", "", 0.0), ("Enter", "", "", 1.0)],
    &[("Shift", "", "", 1.0), ("Z", "\u{A0}্র", "\u{A0}্য", 0.0), ("X", "\u{A0}ো", "\u{A0}ৌ", 0.0), ("C", "\u{A0}ে", "\u{A0}ৈ", 0.0), ("V", "র", "ল", 0.0),
      ("B", "ন", "ণ", 0.0), ("N", "স", "ষ", 0.0), ("M", "ম", "শ", 0.0), (",", "", "", 0.0), (".", "", "", 0.0),
      ("/", "", "", 0.0), ("Shift", "", "", 1.0)],
];

const KEY: f32 = 46.0;
const KEY_HEIGHT: f32 = 50.0;
const KEY_GAP: f32 = 5.0;

/// The rules under the keyboard: a bold name, then keys and what they make.
const BIJOY_RULES: [(&str, &str); 6] = [
    ("কার আগে:", "c j → কে,  d j → কি"),
    ("যুক্তাক্ষর:", "মাঝে g দিন, j g k → ক্ত"),
    ("স্বরবর্ণ:", "g তারপর কার, g f → আ, g d → ই"),
    ("রেফ:", "অক্ষরের পরে A, j A → র্ক"),
    ("য-ফলা, র-ফলা:", "j Z → ক্য, j z → ক্র"),
    ("হসন্ত দেখাতে:", "g দুবার, j g g → ক্‌"),
];

const VOWELS: [(&str, &str); 11] = [
    ("o", "অ"), ("a", "আ\u{A0}া"), ("i", "ই\u{A0}ি"), ("I", "ঈ\u{A0}ী"), ("u", "উ\u{A0}ু"), ("U", "ঊ\u{A0}ূ"),
    ("rri", "ঋ\u{A0}ৃ"), ("e", "এ\u{A0}ে"), ("OI", "ঐ\u{A0}ৈ"), ("O", "ও\u{A0}ো"), ("OU", "ঔ\u{A0}ৌ"),
];

const CONSONANTS: [(&str, &str); 24] = [
    ("kh", "খ"), ("gh", "ঘ"), ("Ng", "ঙ"), ("c", "চ"), ("ch", "ছ"), ("jh", "ঝ"),
    ("NG", "ঞ"), ("T", "ট"), ("Th", "ঠ"), ("D", "ড"), ("Dh", "ঢ"), ("N", "ণ"),
    ("th", "থ"), ("dh", "ধ"), ("f", "ফ"), ("v", "ভ"), ("z", "য"), ("sh", "শ"),
    ("Sh", "ষ"), ("R", "ড়"), ("y", "য়"), ("t``", "ৎ"), ("ng", "\u{A0}ং"), ("^", "\u{A0}ঁ"),
];

const PHONETIC_RULES: [(&str, &str); 6] = [
    ("যুক্তাক্ষর নিজেই হয়:", "kt → ক্ত, shikkha → শিক্ষা"),
    ("রেফ:", "rr, korrm → কর্ম"),
    ("য-ফলা, ব-ফলা:", "kya → ক্যা, sw → স্ব"),
    ("র-ফলা, ঋ-কার:", "kr → ক্র, krri → কৃ"),
    ("দাঁড়ি:", ". → ।, ইংরেজি ডট .`"),
    ("হসন্ত দেখাতে:", ",, দিন, k,, → ক্‌"),
];

/// The title and the line under it. Returns the y below them.
fn head(ctx: &Ctx, title: &str, lead: &str, width: f32) -> f32 {
    let inner = width - 2.0 * PAD;
    ctx.text(title, Rect::new(PAD, 18.0, inner, 28.0), Style::new(18.0).weight(700), INK);
    let style = Style::new(12.5).wrap();
    let height = ctx.height(lead, style, inner);
    ctx.text(lead, Rect::new(PAD, 48.0, inner, height), style, DIM);
    48.0 + height + 14.0
}

/// Rules in two columns, a bold name before each. Returns the y below them.
fn rules(ctx: &Ctx, rules: &[(&str, &str)], y: f32, width: f32) -> f32 {
    let column = (width - 2.0 * PAD - 22.0) / 2.0;
    let line = 24.0;
    for (index, (name, example)) in rules.iter().enumerate() {
        let x = PAD + (index % 2) as f32 * (column + 22.0);
        let top = y + (index / 2) as f32 * line;
        let bold = Style::new(13.0).weight(600);
        let name_width = ctx.gfx.text_width(name, bold) + 6.0;
        ctx.text(name, Rect::new(x, top, name_width, line), bold, INK);
        ctx.text(example, Rect::new(x + name_width, top, column - name_width, line), Style::new(13.0), DIM);
    }
    y + rules.len().div_ceil(2) as f32 * line
}

pub(super) fn draw_bijoy(ctx: &mut Ctx) -> f32 {
    let width = BIJOY_WIDTH;
    let mut y = head(ctx, "বিজয় লেআউট", "কোন বোতামে কোন অক্ষর। Shift চেপে ধরলে বোতামের ওপরের কোণের অক্ষরটা আসে।", width);

    // The keyboard, on a card.
    let inner = width - 2.0 * PAD;
    let board_height = 4.0 * KEY_HEIGHT + 3.0 * KEY_GAP + 20.0;
    card(ctx, PAD, y, inner, board_height);
    let row_width = inner - 20.0;
    for (row_index, row) in ROWS.iter().enumerate() {
        let top = y + 10.0 + row_index as f32 * (KEY_HEIGHT + KEY_GAP);
        // Wide keys share what the ordinary ones leave.
        let ordinary = row.iter().filter(|k| k.3 == 0.0).count() as f32;
        let wide_total: f32 = row.iter().map(|k| k.3).sum();
        let gaps = (row.len() - 1) as f32 * KEY_GAP;
        let wide_unit = if wide_total > 0.0 { (row_width - gaps - ordinary * KEY) / wide_total } else { 0.0 };
        let mut x = PAD + 10.0;
        for &(label, alone, shifted, wide) in row.iter() {
            let key_width = if wide > 0.0 { wide * wide_unit } else { KEY };
            let rect = Rect::new(x, top, key_width, KEY_HEIGHT);
            let off = wide == 0.0 && alone.is_empty();
            ctx.fill(rect, 6.0, if off { Color(0x241C1A, 0.45) } else { BOX });
            ctx.outline(rect, 6.0, BORDER);
            ctx.fill(Rect::new(x + 2.0, top + KEY_HEIGHT - 1.0, key_width - 4.0, 1.0), 0.0, BORDER);
            if wide > 0.0 {
                ctx.text(label, Rect::new(x + 10.0, top, key_width - 12.0, KEY_HEIGHT), Style::new(11.5), FAINT);
            } else {
                ctx.text(label, Rect::new(x + 5.0, top + 2.0, 20.0, 15.0), Style::new(10.5), FAINT);
                if !shifted.is_empty() {
                    ctx.text(shifted, Rect::new(x + 4.0, top + 1.0, key_width - 9.0, 18.0), Style::new(13.0).align(Align::Right), ORANGE);
                }
                if !alone.is_empty() {
                    ctx.text(alone, Rect::new(x, top + 18.0, key_width, 28.0), Style::new(19.0).align(Align::Center), INK);
                }
            }
            x += key_width + KEY_GAP;
        }
    }
    y += board_height + 10.0;

    // What the two kinds of letters mean.
    let legend = Style::new(12.0);
    ctx.text("বড় অক্ষর: শুধু বোতাম", Rect::new(PAD, y, 160.0, 18.0), legend, DIM);
    ctx.text("কমলা: Shift + বোতাম", Rect::new(PAD + 170.0, y, 200.0, 18.0), legend, ORANGE);
    y += 18.0 + 12.0;

    rules(ctx, &BIJOY_RULES, y, width) + 18.0
}

pub(super) fn draw_phonetic(ctx: &mut Ctx) -> f32 {
    let width = PHONETIC_WIDTH;
    let lead = "উচ্চারণ যেমন, ইংরেজি অক্ষরে তেমন লিখুন: ami → আমি, bangla → বাংলা। বানান মনে না পড়লে তালিকা থেকে ঠিক শব্দটা বেছে নিন।";
    let mut y = head(ctx, "ফোনেটিক গাইড", lead, width);
    y = pairs(ctx, "স্বরবর্ণ আর কার", &VOWELS, y, width);
    y = pairs(ctx, "যেসব বর্ণ একটু আলাদা (বড় হাতের অক্ষরে অন্য বর্ণ: t → ত, T → ট)", &CONSONANTS, y + 6.0, width);
    rules(ctx, &PHONETIC_RULES, y + 12.0, width) + 18.0
}

/// A heading and a grid of roman → Bangla chips, six to a row. Returns the y below them.
fn pairs(ctx: &Ctx, heading: &str, list: &[(&str, &str)], y: f32, width: f32) -> f32 {
    ctx.text(heading, Rect::new(PAD, y, width - 2.0 * PAD, 18.0), Style::new(12.0).weight(600), ORANGE);
    let top = y + 22.0;
    let gap = 5.0;
    let chip = (width - 2.0 * PAD - 5.0 * gap) / 6.0;
    let height = 30.0;
    for (index, (roman, bangla)) in list.iter().enumerate() {
        let x = PAD + (index % 6) as f32 * (chip + gap);
        let row_top = top + (index / 6) as f32 * (height + gap);
        let rect = Rect::new(x, row_top, chip, height);
        ctx.fill(rect, 6.0, BOX);
        ctx.outline(rect, 6.0, BORDER);
        ctx.text(roman, Rect::new(x + 8.0, row_top, chip / 2.0, height), Style::new(12.0), DIM);
        ctx.text(bangla, Rect::new(x, row_top, chip - 8.0, height), Style::new(15.0).align(Align::Right), INK);
    }
    top + list.len().div_ceil(6) as f32 * (height + gap) - gap + 10.0
}
