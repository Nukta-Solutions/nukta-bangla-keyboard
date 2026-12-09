//! NuktaBanglaSettings.exe: সেটিংস and the About box, opened from the top bar and the tray menu. The
//! counterpart of `Sources/NuktaInputMethod/SettingsWindow.swift`: the same settings, and every change
//! is saved (to settings.json) and taken up by every app straight away.
//!
//! Both windows follow the approved designs (`windows/design/settings-preview.html`,
//! `about-preview.html`): dark, drawn with Direct2D (`nukta_bangla::gfx`), Bangla in Noto Serif
//! Bengali. Settings has two columns: the layout and typing mode on the left, suggestions and
//! shortcuts on the right. With বিজয় only the layout shows, across the whole width: Bijoy uses
//! none of the rest. Under the layout (and the typing mode), the update card: the daily check's
//! switch and "এখনই দেখুন".
//!
//! The update dialog (`update-preview.html`) is a third window. The top bar opens it when its daily
//! check finds a new version (`--update-background`: shown without taking the keyboard, so typing
//! in the app underneath goes on); "এখনই দেখুন" opens it too. Its buttons wait a second before they
//! answer, and Enter and Space press none of them, so a keystroke meant for the app can't.
//! ডাউনলোড fetches the installer right there, with a progress bar, and runs it (`/SILENT`); a
//! release without one opens its GitHub page instead.
//!
//! The installer also runs it to add the keyboard to the user's languages and to remove it:
//!
//! ```text
//! NuktaBanglaSettings.exe            the settings window
//! NuktaBanglaSettings.exe --about    the about box
//! NuktaBanglaSettings.exe --update   the update dialog, for what update.json last found
//! NuktaBanglaSettings.exe --update-background   the same, without taking the keyboard
//! NuktaBanglaSettings.exe --learned            কিবোর্ড যা শিখেছে: what it learned (app/learned.rs)
//! NuktaBanglaSettings.exe --shortcuts          আপনার শর্টকাট করা শব্দ: the user's shortcuts (app/shortcuts.rs)
//! NuktaBanglaSettings.exe --bijoy-layout       বিজয় লেআউট: the keyboard drawn out (app/guide.rs)
//! NuktaBanglaSettings.exe --phonetic-guide     ফোনেটিক গাইড: how to type phonetic (app/guide.rs)
//! NuktaBanglaSettings.exe --enable   add নুকতা বাংলা to this user's keyboards
//! NuktaBanglaSettings.exe --show-bar show the top bar from now on (after every install)
//! NuktaBanglaSettings.exe --first-install   English, ফোনেটিক for F12, ফোনেটিক আগে typing
//! NuktaBanglaSettings.exe --disable  remove it
//! NuktaBanglaSettings.exe --uninstall    আনইন্সটল: asks first, then runs the uninstaller
//! NuktaBanglaSettings.exe --uninstalled  the uninstaller's: sends the uninstall signal
//! ```
//!
//! আনইন্সটল (settings' link at the very bottom) asks in a small window of its own, where a tick
//! also removes the settings and what the keyboard learned (the uninstaller removes them if
//! `uninstall-wipe` is in the data folder). It then runs Windows' uninstaller with `/SILENT`, so
//! there is no second question, and closes every window of ours. The uninstaller runs
//! `--uninstalled`, which sends the uninstall signal if ব্যবহারের ডাটা is on, and at its end opens
//! the website's form asking why (installer/nukta-bangla.iss), the same from Settings → Apps.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("NuktaBanglaSettings is the Windows settings program; it does nothing elsewhere.");
}

#[cfg(windows)]
fn main() {
    nukta_bangla::crash::install("settings");
    std::process::exit(app::main());
}

#[cfg(windows)]
mod app {
    // Inline modules look in src/bin/app/: the dialog lives beside this file instead.
    #[path = "../settings/shortcuts.rs"]
    mod shortcuts;
    #[path = "../settings/learned.rs"]
    mod learned;
    #[path = "../settings/guide.rs"]
    mod guide;

    use std::cell::RefCell;
    use std::time::{Duration, Instant};

    use nukta_bangla::gfx::{wide, Align, Canvas, Color, Gfx, Icon, Rect, Style};
    use nukta_bangla::phonetic::TypingMode;
    use nukta_bangla::settings::{Layout, PopupDirection, PopupPosition, Settings};
    use nukta_bangla::update::{self, Release};
    use nukta_bangla::win;
    use nukta_riti::shortcuts::Shortcuts;
    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
    use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, ScreenToClient, HDC, PAINTSTRUCT};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_SYSTEM_AWARE};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_NEXT,
        VK_PRIOR, VK_UP,
    };
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::*;

    const SETTINGS_CLASS: PCWSTR = w!("NuktaBanglaSettings");
    const ABOUT_CLASS: PCWSTR = w!("NuktaBanglaAbout");
    const UPDATE_CLASS: PCWSTR = w!("NuktaBanglaUpdate");
    const SHORTCUTS_CLASS: PCWSTR = w!("NuktaBanglaShortcuts");
    const LEARNED_CLASS: PCWSTR = w!("NuktaBanglaLearned");
    const BIJOY_CLASS: PCWSTR = w!("NuktaBanglaBijoyLayout");
    const PHONETIC_CLASS: PCWSTR = w!("NuktaBanglaPhoneticGuide");
    const UNINSTALL_CLASS: PCWSTR = w!("NuktaBanglaUninstall");
    /// Every window of ours: all close before the uninstaller runs.
    const ALL_CLASSES: [PCWSTR; 8] = [
        SETTINGS_CLASS, ABOUT_CLASS, UPDATE_CLASS, SHORTCUTS_CLASS, LEARNED_CLASS, BIJOY_CLASS, PHONETIC_CLASS, UNINSTALL_CLASS,
    ];
    /// In the data folder: the uninstaller removes the folder too (installer/nukta-bangla.iss).
    const WIPE_MARKER: &str = "uninstall-wipe";
    /// Re-reads the settings file now and then: the layout can change from the top bar meanwhile.
    const WATCH_TIMER: usize = 1;
    /// The update dialog's buttons start answering a second after it opens.
    const GUARD_TIMER: usize = 2;
    const GUARD: Duration = Duration::from_millis(1000);
    /// "এখনই দেখুন" got its answer: WPARAM is a `Check`.
    const WM_CHECKED: u32 = WM_APP + 1;
    /// The installer's download: WPARAM is how far, in thousandths (`UNKNOWN` without a size).
    const WM_PROGRESS: u32 = WM_APP + 2;
    /// The download finished: WPARAM is 1 if the installer is ready to run.
    const WM_DOWNLOADED: u32 = WM_APP + 3;
    const UNKNOWN: usize = usize::MAX;
    const WM_MOUSELEAVE: u32 = 0x02A3;

    // MARK: The design (settings-preview.html), in DIPs.

    const SETTINGS_WIDTH: f32 = 860.0;
    /// The settings window is at most this tall; the rest scrolls.
    const SETTINGS_MAX_HEIGHT: f32 = 640.0;
    /// One wheel notch.
    const WHEEL_STEP: f32 = 64.0;
    /// The scrollbar: its distance from the window's edges, and its width.
    const BAR_INSET: f32 = 6.0;
    const BAR_WIDTH: f32 = 6.0;
    const ABOUT_WIDTH: f32 = 400.0;
    const UPDATE_WIDTH: f32 = 420.0;
    const UNINSTALL_WIDTH: f32 = 460.0;
    const PAD: f32 = 24.0;
    const GAP: f32 = 16.0;
    const CARD_PAD: f32 = 16.0;

    const BG: Color = Color(0x0D0807, 1.0);
    const CARD: Color = Color(0x161110, 1.0);
    const BOX: Color = Color(0x241C1A, 1.0);
    const BOX_HOVER: Color = Color(0x2B2220, 1.0);
    const BORDER: Color = Color(0x2D2827, 1.0);
    const INK: Color = Color(0xFFFFFF, 0.92);
    const DIM: Color = Color(0xFFFFFF, 0.56);
    const FAINT: Color = Color(0xFFFFFF, 0.32);
    const ORANGE: Color = Color(0xE87A1E, 1.0);
    const MODE_ON: Color = Color(0x2A1A13, 1.0);
    const TOGGLE_OFF: Color = Color(0x3A3230, 1.0);
    const WHITE: Color = Color(0xFFFFFF, 1.0);
    /// আনইন্সটল করুন: the one red button.
    const RED: Color = Color(0xC42B1C, 1.0);

    const KEYBOARD: Icon = Icon {
        view: 24.0,
        paths: &[
            "M10 8h.01", "M12 12h.01", "M14 8h.01", "M16 12h.01", "M18 8h.01", "M6 8h.01", "M7 16h10", "M8 12h.01",
            "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
        ],
    };
    const TYPE: Icon = Icon { view: 24.0, paths: &["M12 4v16", "M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2", "M9 20h6"] };
    const LIST: Icon = Icon {
        view: 24.0,
        paths: &["M3 12h.01", "M3 18h.01", "M3 6h.01", "M8 12h13", "M8 18h13", "M8 6h13"],
    };
    const REFRESH: Icon = Icon {
        view: 24.0,
        paths: &[
            "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8", "M21 3v5h-5",
            "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16", "M8 16H3v5",
        ],
    };
    const BOOK: Icon = Icon {
        view: 24.0,
        paths: &[
            "M12 7v14",
            "M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z",
        ],
    };
    const ZAP: Icon = Icon {
        view: 24.0,
        paths: &["M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"],
    };
    const MESSAGE: Icon = Icon {
        view: 24.0,
        paths: &["M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"],
    };
    const LANGUAGES: Icon = Icon {
        view: 24.0,
        paths: &["m5 8 6 6", "m4 14 6-6 2-3", "M2 5h12", "M7 2h1", "m22 22-5-10-5 10", "M14 18h6"],
    };
    const POWER: Icon = Icon { view: 24.0, paths: &["M12 2v10", "M18.4 6.6a9 9 0 1 1-12.77.04"] };
    const INFO: Icon = Icon {
        view: 24.0,
        paths: &["M12 2a10 10 0 1 0 0 20a10 10 0 1 0 0-20z", "M12 16v-4", "M12 8h.01"],
    };
    const SLIDERS: Icon = Icon {
        view: 24.0,
        paths: &["M10 5H3", "M12 19H3", "M14 3v4", "M16 17v4", "M21 12h-9", "M21 19h-5", "M21 5h-7", "M8 10v4", "M8 12H3"],
    };
    const PANELS: Icon = Icon {
        view: 24.0,
        paths: &["M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z", "M3 9h18", "M9 21V9"],
    };
    const SPARKLES: Icon = Icon {
        view: 24.0,
        paths: &["M9.94 15.5A2 2 0 0 0 8.5 14.06l-6.14-1.58a.5.5 0 0 1 0-.96L8.5 9.94A2 2 0 0 0 9.94 8.5l1.58-6.14a.5.5 0 0 1 .96 0L14.06 8.5A2 2 0 0 0 15.5 9.94l6.14 1.58a.5.5 0 0 1 0 .96L15.5 14.06a2 2 0 0 0-1.44 1.44l-1.58 6.14a.5.5 0 0 1-.96 0z"],
    };
    const COMMAND: Icon = Icon {
        view: 24.0,
        paths: &["M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3"],
    };

    const CHECK: Icon = Icon { view: 24.0, paths: &["M20 6 9 17l-5-5"] };

    const MODES: [(TypingMode, &str, &str); 3] = [
        (TypingMode::PhoneticFirst, "ফোনেটিক আগে",
         "যেমন লিখবেন, তেমন বসবে। যে শব্দ বাছবেন, পরের বার সেটা আগে আসবে।"),
        (TypingMode::Smart, "স্মার্ট", "ঠিক বানানের শব্দ নিজেই বসে: sonar → সোনার"),
        (TypingMode::PhoneticOnly, "শুধু ফোনেটিক", "শব্দের লিস্ট আসে না।"),
    ];

    /// What a click on a part of the settings window does.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Action {
        Layout(Layout),
        Mode(TypingMode),
        Colon(bool),
        ToggleSound,
        Autocorrect,
        Emoji,
        EnglishWord,
        Position(PopupPosition),
        Direction(PopupDirection),
        AutoUpdate,
        CheckNow,
        /// মতামত দিন: the feedback page in the browser.
        Feedback,
        /// ব্যবহারের ডাটা পাঠান.
        UsageStats,
        /// প্রাইভেসি পলিসি, under ব্যবহারের ডাটা পাঠান: the website's privacy page.
        Privacy,
        /// কোন বোতামে কী / কীভাবে লিখবেন, under the layout switch.
        OpenBijoyLayout,
        OpenPhoneticGuide,
        /// সাজান…: opens the shortcuts dialog.
        OpenShortcuts,
        // The shortcuts dialog: its button, and a row or its × (by index in the list).
        SaveShortcut,
        EditShortcut(usize),
        RemoveShortcut(usize),
        /// দেখুন…: opens the dialog of what the keyboard learned.
        OpenLearned,
        // That dialog: a row's ×, its buttons, and the answer to an import's question.
        ForgetLearned(usize),
        ExportLearned,
        ImportLearned,
        ForgetAll,
        KeepMyShortcuts,
        TakeFileShortcuts,
        // The update dialog.
        Download,
        Later,
        Skip,
        ReleasePage,
        /// নুকতা বাংলা আনইন্সটল করুন, at the bottom of settings: opens the question.
        Uninstall,
        // The question: its tick (remove the settings too), and its two buttons.
        UninstallWipe,
        UninstallConfirm,
        UninstallCancel,
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Screen {
        Settings,
        About,
        Update,
        Shortcuts,
        Learned,
        BijoyLayout,
        PhoneticGuide,
        Uninstall,
    }

    /// Where the update dialog's ডাউনলোড is.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Download {
        Idle,
        /// Thousandths done, if the size is known.
        Downloading(Option<u16>),
        Failed,
        /// Downloaded, but the installer didn't start (Windows' permission prompt said no).
        NotStarted,
    }

    /// Where "এখনই দেখুন" is.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Check {
        Idle,
        Checking,
        Failed,
        Latest,
        Found,
    }

    impl Check {
        fn from_code(code: usize) -> Check {
            match code {
                1 => Check::Latest,
                2 => Check::Found,
                _ => Check::Failed,
            }
        }

        fn code(self) -> usize {
            match self {
                Check::Latest => 1,
                Check::Found => 2,
                _ => 0,
            }
        }
    }

    struct App {
        window: HWND,
        screen: Screen,
        gfx: Gfx,
        settings: Settings,
        dpi: f32,
        hover: Option<Action>,
        /// Clickable areas from the last drawing, in DIPs.
        hits: Vec<(Rect, Action)>,
        /// The content height the window was last sized to, in DIPs.
        height: f32,
        /// The window's client height, in DIPs: the content's, up to the screen's limit.
        view: f32,
        /// How far the content is scrolled up, in DIPs.
        scroll: f32,
        /// While the scrollbar's thumb is dragged: the pointer's y and the scroll when it started.
        drag: Option<(f32, f32)>,
        /// The update dialog's release.
        release: Option<Release>,
        check: Check,
        /// When the window opened: the update dialog's buttons wait for `GUARD`.
        opened: Instant,
        download: Download,
        /// The user's shortcuts: their number on the settings card, the list in their dialog.
        shortcuts: Shortcuts,
        shortcut_count: usize,
        /// The shortcuts dialog's edit controls and state.
        dialog: Option<shortcuts::Dialog>,
        /// How many new words have been learned, for the settings card.
        learned_count: usize,
        /// The state of the dialog of what the keyboard learned.
        learned: Option<learned::State>,
        /// The uninstall question: remove the settings and what was learned too.
        wipe: bool,
        /// The uninstaller didn't start (Windows' permission prompt said no).
        uninstall_failed: bool,
    }

    thread_local! {
        static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    }

    fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
        APP.with(|app| app.try_borrow_mut().ok().and_then(|mut app| app.as_mut().map(f)))
    }

    pub fn main() -> i32 {
        let argument = std::env::args().nth(1).unwrap_or_default();
        match argument.as_str() {
            "--enable" => {
                let directory = win::prepare_data_directory();
                // The installer's first step, before this version writes any setting: whether this
                // install is an update, for the install signal (usage.rs).
                if Settings::new(&directory).send_usage_stats() {
                    nukta_bangla::usage::decide_upgrade(&directory);
                }
                if win::enable_for_user(true).is_ok() { 0 } else { 1 }
            }
            "--disable" => {
                if win::enable_for_user(false).is_ok() { 0 } else { 1 }
            }
            "--show-bar" => {
                // An install ends with the top bar on screen, even if it was left in the tray
                // before: uninstalling keeps the settings file, and an update keeps it too.
                Settings::new(&win::prepare_data_directory()).set_bar_visible(true);
                0
            }
            "--first-install" => {
                // Nothing installed before: start in English, with phonetic as the layout F12 turns
                // on and the recommended typing mode (ফোনেটিক আগে), whatever settings an earlier
                // install left behind.
                let mut settings = Settings::new(&win::prepare_data_directory());
                settings.set_english(true);
                settings.set_layout(Layout::Phonetic);
                settings.set_typing_mode(TypingMode::default());
                0
            }
            "--about" => run_window(Screen::About, true),
            "--update" => run_window(Screen::Update, true),
            "--update-background" => run_window(Screen::Update, false),
            "--shortcuts" => run_window(Screen::Shortcuts, true),
            "--learned" => run_window(Screen::Learned, true),
            "--bijoy-layout" => run_window(Screen::BijoyLayout, true),
            "--phonetic-guide" => run_window(Screen::PhoneticGuide, true),
            "--uninstall" => run_window(Screen::Uninstall, true),
            "--uninstalled" => {
                uninstalled();
                0
            }
            _ => run_window(Screen::Settings, true),
        }
    }

    /// The version in Bangla digits (১.০.১).
    fn bangla_version() -> String {
        update::bangla_digits(update::CURRENT)
    }

    // MARK: The window

    /// `activate`: false opens the window without taking the keyboard from the app in front.
    fn run_window(screen: Screen, activate: bool) -> i32 {
        let (class_name, title, width) = match screen {
            Screen::Settings => (SETTINGS_CLASS, "নুকতা বাংলা — সেটিংস", SETTINGS_WIDTH),
            Screen::About => (ABOUT_CLASS, "নুকতা বাংলা সম্পর্কে", ABOUT_WIDTH),
            Screen::Update => (UPDATE_CLASS, "নুকতা বাংলা আপডেট", UPDATE_WIDTH),
            Screen::Shortcuts => (SHORTCUTS_CLASS, "নুকতা বাংলা — আপনার শর্টকাট করা শব্দ", shortcuts::WIDTH),
            Screen::Learned => (LEARNED_CLASS, "নুকতা বাংলা — কিবোর্ড যা শিখেছে", learned::WIDTH),
            Screen::BijoyLayout => (BIJOY_CLASS, "নুকতা বাংলা — বিজয় লেআউট", guide::BIJOY_WIDTH),
            Screen::PhoneticGuide => (PHONETIC_CLASS, "নুকতা বাংলা — ফোনেটিক গাইড", guide::PHONETIC_WIDTH),
            Screen::Uninstall => (UNINSTALL_CLASS, "নুকতা বাংলা আনইন্সটল", UNINSTALL_WIDTH),
        };
        unsafe {
            // One window of each: a second start brings the first forward.
            if let Ok(existing) = FindWindowW(class_name, None) {
                if activate {
                    let _ = ShowWindow(existing, SW_RESTORE);
                    let _ = SetForegroundWindow(existing);
                }
                return 0;
            }
            // The update dialog shows what the last check found, if that is newer than this build.
            let mut release = None;
            if screen == Screen::Update {
                let mut state = update::State::load(&win::data_directory());
                match &state.latest {
                    Some(latest) if update::is_newer(&latest.version, update::CURRENT) => release = Some(latest.clone()),
                    _ => return 0,
                }
                // Not again for a day, whichever button is clicked.
                state.mark_shown(update::now());
                state.save();
            }
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
            let Ok(gfx) = Gfx::new(win::bangla_font_for_program().as_deref()) else { return 1 };
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_procedure),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                // The logo, from the program's icon resource 1 (installer/nukta-bangla.rc).
                hIcon: LoadIconW(Some(instance.into()), PCWSTR(1 as *const u16)).unwrap_or_default(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassExW(&class);

            let title = wide(title);
            let style = match screen {
                Screen::Settings => WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                Screen::About | Screen::Update | Screen::Learned | Screen::BijoyLayout | Screen::PhoneticGuide | Screen::Uninstall => {
                    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU
                }
                // Its text boxes are child windows: drawing stays off them.
                Screen::Shortcuts => WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN,
            };
            let Ok(window) = CreateWindowExW(
                WINDOW_EX_STYLE(0), class_name, PCWSTR(title.as_ptr()), style,
                CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, None, None, Some(instance.into()), None,
            ) else {
                return 1;
            };
            dark_title_bar(window);

            let dpi = GetDpiForSystem().max(96) as f32;
            let directory = win::prepare_data_directory();
            let settings = Settings::new(&directory);
            let mut shortcuts = Shortcuts::new(&directory);
            let list: Vec<_> = shortcuts.all().into_iter().collect();
            let shortcut_count = list.len();
            let dialog = (screen == Screen::Shortcuts).then(|| shortcuts::Dialog::new(window, dpi, list));
            APP.with(|app| {
                *app.borrow_mut() = Some(App {
                    window, screen, gfx, settings, dpi, hover: None, hits: Vec::new(), height: 0.0,
                    view: 0.0, scroll: 0.0, drag: None,
                    release, check: Check::Idle, opened: Instant::now(), download: Download::Idle,
                    shortcuts, shortcut_count, dialog,
                    learned_count: if screen == Screen::Settings { learned::learned_count() } else { 0 },
                    learned: (screen == Screen::Learned).then(learned::State::new),
                    wipe: false, uninstall_failed: false,
                })
            });

            // Sized around the content (up to the screen's limit), centred on the screen.
            let view = fit_view(screen, content_height(), dpi);
            resize(window, width, view, dpi, true);
            shortcuts::place();
            if activate {
                let _ = ShowWindow(window, SW_SHOW);
            } else {
                // In front of the other windows, but the app being typed in keeps the keyboard. Not
                // ShowWindow: its first call in a program follows how the program was started
                // (activated), whatever it is asked.
                let _ = SetWindowPos(
                    window, Some(HWND_TOP), 0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            with_app(|app| app.opened = Instant::now());
            match screen {
                Screen::Settings => {
                    SetTimer(Some(window), WATCH_TIMER, 1000, None);
                }
                Screen::Update => {
                    SetTimer(Some(window), GUARD_TIMER, GUARD.as_millis() as u32, None);
                }
                Screen::About | Screen::BijoyLayout | Screen::PhoneticGuide | Screen::Uninstall => {}
                Screen::Shortcuts => shortcuts::focus_code(),
                Screen::Learned => {
                    // Typing in an app meanwhile learns more: shown as it happens.
                    SetTimer(Some(window), WATCH_TIMER, 1000, None);
                }
            }

            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                // The shortcuts dialog: Tab between its boxes, Enter saves, Esc closes.
                if screen == Screen::Shortcuts && IsDialogMessageW(window, &message).as_bool() {
                    continue;
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            0
        }
    }

    /// Windows draws the title bar dark, in the window's colours (Windows 11; Windows 10 shows its
    /// own dark title bar).
    fn dark_title_bar(window: HWND) {
        unsafe {
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(window, DWMWINDOWATTRIBUTE(20), &on as *const BOOL as *const _, 4);
            let caption = COLORREF(0x0012_131A); // #1A1312, as BGR
            let _ = DwmSetWindowAttribute(window, DWMWINDOWATTRIBUTE(35), &caption as *const COLORREF as *const _, 4);
            let text = COLORREF(0x00C8_C8C8);
            let _ = DwmSetWindowAttribute(window, DWMWINDOWATTRIBUTE(36), &text as *const COLORREF as *const _, 4);
        }
    }

    /// Sizes the window's client area to `width` × `height` DIPs; `center` also centres it.
    fn resize(window: HWND, width: f32, height: f32, dpi: f32, center: bool) {
        unsafe {
            let style = WINDOW_STYLE(GetWindowLongW(window, GWL_STYLE) as u32);
            let mut frame = RECT { left: 0, top: 0, right: (width * dpi / 96.0).round() as i32, bottom: (height * dpi / 96.0).round() as i32 };
            let _ = AdjustWindowRectEx(&mut frame, style, false, WINDOW_EX_STYLE(0));
            let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
            if center {
                let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
                let y = ((GetSystemMetrics(SM_CYSCREEN) - h) / 3).max(0);
                // Not activated here, even while hidden: showing the window decides that.
                let _ = SetWindowPos(window, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            } else {
                let _ = SetWindowPos(window, None, 0, 0, w, h, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE);
            }
        }
    }

    /// The content's height now, from a layout pass without drawing.
    fn content_height() -> f32 {
        with_app(|app| {
            let mut ctx = Ctx { canvas: None, gfx: &app.gfx, hover: None, hits: Vec::new(), dy: 0.0 };
            let height = match app.screen {
                Screen::Settings => draw_settings(&mut ctx, &app.settings, app.check, app.shortcut_count, app.learned_count),
                Screen::About => draw_about(&mut ctx, app.check),
                Screen::Update => draw_update(&mut ctx, app.release.as_ref(), true, app.download),
                Screen::Shortcuts => app.dialog.as_ref().map_or(400.0, |d| shortcuts::draw(&mut ctx, d)),
                Screen::Learned => app.learned.as_ref().map_or(400.0, |state| learned::draw(&mut ctx, state)),
                Screen::BijoyLayout => guide::draw_bijoy(&mut ctx),
                Screen::PhoneticGuide => guide::draw_phonetic(&mut ctx),
                Screen::Uninstall => draw_uninstall(&mut ctx, app.wipe, app.uninstall_failed),
            };
            app.height = height;
            height
        })
        .unwrap_or(400.0)
    }

    fn screen_width(screen: Screen) -> f32 {
        match screen {
            Screen::Settings => SETTINGS_WIDTH,
            Screen::About => ABOUT_WIDTH,
            Screen::Update => UPDATE_WIDTH,
            Screen::Shortcuts => shortcuts::WIDTH,
            Screen::Learned => learned::WIDTH,
            Screen::BijoyLayout => guide::BIJOY_WIDTH,
            Screen::PhoneticGuide => guide::PHONETIC_WIDTH,
            Screen::Uninstall => UNINSTALL_WIDTH,
        }
    }

    /// The client height for `content` DIPs of content: all of it if it fits, else what the screen
    /// (and for settings, `SETTINGS_MAX_HEIGHT`) allows, with the rest scrolling. Kept in `App`.
    fn fit_view(screen: Screen, content: f32, dpi: f32) -> f32 {
        let mut work = RECT::default();
        let work_height = unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut RECT as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
        }
        .ok()
        .map(|_| (work.bottom - work.top) as f32 * 96.0 / dpi)
        .unwrap_or(720.0);
        // Room for the title bar and frame.
        let mut limit = (work_height - 60.0).max(240.0);
        if matches!(screen, Screen::Settings | Screen::Shortcuts | Screen::Learned) {
            limit = limit.min(SETTINGS_MAX_HEIGHT);
        }
        let view = content.min(limit);
        with_app(|app| {
            app.view = view;
            app.scroll = app.scroll.clamp(0.0, (content - view).max(0.0));
        });
        view
    }

    /// After a change: the window follows the content's height (বিজয় ⇄ ফোনেটিক), and redraws.
    fn refresh() {
        let Some((window, old_height, dpi, screen)) = with_app(|app| (app.window, app.height, app.dpi, app.screen)) else { return };
        let height = content_height();
        if (height - old_height).abs() > 0.5 {
            let old_view = with_app(|app| app.view).unwrap_or(0.0);
            let view = fit_view(screen, height, dpi);
            if (view - old_view).abs() > 0.5 {
                resize(window, screen_width(screen), view, dpi, false);
            }
        }
        shortcuts::place();
        unsafe {
            let _ = InvalidateRect(Some(window), None, false);
        }
    }

    // MARK: Scrolling

    fn max_scroll(app: &App) -> f32 {
        (app.height - app.view).max(0.0)
    }

    /// The scrollbar's thumb, in window DIPs; None when everything fits.
    fn thumb(app: &App) -> Option<Rect> {
        let max = max_scroll(app);
        if max <= 0.0 {
            return None;
        }
        let track = app.view - 2.0 * BAR_INSET;
        let height = (track * app.view / app.height).max(40.0).min(track);
        let top = BAR_INSET + (track - height) * app.scroll / max;
        Some(Rect::new(screen_width(app.screen) - BAR_INSET - BAR_WIDTH, top, BAR_WIDTH, height))
    }

    fn scroll_to(target: f32) {
        let window = with_app(|app| {
            let scroll = target.clamp(0.0, max_scroll(app));
            let moved = (scroll - app.scroll).abs() > 0.01;
            app.scroll = scroll;
            moved.then_some(app.window)
        })
        .flatten();
        if let Some(window) = window {
            shortcuts::place();
            unsafe {
                let _ = InvalidateRect(Some(window), None, false);
            }
            rehover(window);
        }
    }

    fn scroll_by(delta: f32) {
        if let Some(scroll) = with_app(|app| app.scroll) {
            scroll_to(scroll + delta);
        }
    }

    /// After scrolling, what is under the pointer has changed.
    fn rehover(window: HWND) {
        let mut point = POINT::default();
        let mut client = RECT::default();
        unsafe {
            if GetCursorPos(&mut point).is_err() || !ScreenToClient(window, &mut point).as_bool() {
                return;
            }
            let _ = GetClientRect(window, &mut client);
        }
        let inside = point.x >= 0 && point.y >= 0 && point.x < client.right && point.y < client.bottom;
        set_hover(if inside { action_at_point(point.x as f32, point.y as f32) } else { None });
    }

    /// The pointer's position from a mouse message, in window DIPs.
    fn point_dip(lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xFFFF) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
        let dpi = with_app(|app| app.dpi).unwrap_or(96.0);
        (x * 96.0 / dpi, y * 96.0 / dpi)
    }

    /// A press on the scrollbar strip: the thumb starts a drag, the track pages. True if it was there.
    fn press_bar(window: HWND, lparam: LPARAM) -> bool {
        let (x, y) = point_dip(lparam);
        let Some((thumb, scroll, view)) = with_app(|app| thumb(app).map(|t| (t, app.scroll, app.view))).flatten() else { return false };
        if x < thumb.left - 6.0 {
            return false;
        }
        if y >= thumb.top && y <= thumb.top + thumb.height() {
            with_app(|app| app.drag = Some((y, scroll)));
            unsafe {
                SetCapture(window);
                let _ = InvalidateRect(Some(window), None, false);
            }
        } else {
            let page = view * 0.9;
            scroll_by(if y < thumb.top { -page } else { page });
        }
        true
    }

    /// The thumb follows the pointer while it is dragged. True while dragging.
    fn drag_bar(lparam: LPARAM) -> bool {
        let (_, y) = point_dip(lparam);
        let Some(target) = with_app(|app| {
            let (start_y, start_scroll) = app.drag?;
            let thumb = thumb(app)?;
            let travel = app.view - 2.0 * BAR_INSET - thumb.height();
            Some(start_scroll + (y - start_y) * max_scroll(app) / travel.max(1.0))
        })
        .flatten() else {
            return false;
        };
        scroll_to(target);
        true
    }

    /// Ends a drag of the thumb. True if one was going on.
    fn release_bar(window: HWND) -> bool {
        let dragging = with_app(|app| app.drag.take().is_some()).unwrap_or(false);
        if dragging {
            unsafe {
                let _ = ReleaseCapture();
                let _ = InvalidateRect(Some(window), None, false);
            }
        }
        dragging
    }

    // MARK: Drawing, and where the clicks go

    /// One pass over the layout: draws when there is a canvas, and records the clickable parts.
    struct Ctx<'a, 'b> {
        canvas: Option<&'a Canvas<'b>>,
        gfx: &'a Gfx,
        hover: Option<Action>,
        hits: Vec<(Rect, Action)>,
        /// How far the content is scrolled up: drawing moves up by it; the clickable parts stay in
        /// content coordinates.
        dy: f32,
    }

    impl Ctx<'_, '_> {
        /// Where a content rectangle is drawn, after scrolling.
        fn at(&self, rect: Rect) -> Rect {
            Rect::new(rect.left, rect.top - self.dy, rect.width(), rect.height())
        }

        fn circle(&self, x: f32, y: f32, radius: f32, color: Color, outline: f32) {
            if let Some(c) = self.canvas {
                c.circle(x, y - self.dy, radius, color, outline);
            }
        }

        fn logo(&self, x: f32, y: f32, width: f32) {
            if let Some(c) = self.canvas {
                c.logo(x, y - self.dy, width);
            }
        }

        fn fill(&self, rect: Rect, radius: f32, color: Color) {
            if let Some(c) = self.canvas {
                c.fill_round(self.at(rect), radius, color);
            }
        }

        fn brand(&self, rect: Rect, radius: f32) {
            if let Some(c) = self.canvas {
                c.fill_round_brand(self.at(rect), radius);
            }
        }

        fn outline(&self, rect: Rect, radius: f32, color: Color) {
            if let Some(c) = self.canvas {
                c.stroke_round(self.at(rect), radius, color);
            }
        }

        fn text(&self, text: &str, rect: Rect, style: Style, color: Color) {
            if let Some(c) = self.canvas {
                c.text(text, self.at(rect), style, color);
            }
        }

        fn icon(&self, icon: &Icon, x: f32, y: f32, size: f32, color: Color) {
            if let Some(c) = self.canvas {
                c.icon_stroke(icon, x, y - self.dy, size, color, 1.5 * size / 24.0);
            }
        }

        /// Height of wrapped text.
        fn height(&self, text: &str, style: Style, width: f32) -> f32 {
            self.gfx.text_height(text, style, width)
        }

        /// A clickable part; true when the pointer is over it.
        fn hit(&mut self, rect: Rect, action: Action) -> bool {
            self.hits.push((rect, action));
            self.hover == Some(action)
        }

        /// A card's heading, with its icon. Returns the y below it.
        fn heading(&self, icon: &Icon, text: &str, x: f32, y: f32, width: f32) -> f32 {
            self.icon(icon, x, y + 2.0, 16.0, Color(0xFFFFFF, 0.75));
            self.text(text, Rect::new(x + 24.0, y - 2.0, width - 24.0, 24.0), Style::new(14.5).weight(600), INK);
            y + 22.0 + 12.0
        }

        /// A segmented control: one choice of several. `big` adds a second line under each.
        fn segments(&mut self, rect: Rect, choices: &[(&str, Option<&str>, Action, bool)]) {
            self.fill(rect, 8.0, BOX);
            self.outline(rect, 8.0, BORDER);
            let inner = rect.inset(3.0);
            let each = (inner.width() - 3.0 * (choices.len() as f32 - 1.0)) / choices.len() as f32;
            for (index, (label, sub, action, on)) in choices.iter().enumerate() {
                let part = Rect::new(inner.left + index as f32 * (each + 3.0), inner.top, each, inner.height());
                let hovered = self.hit(part, *action);
                if *on {
                    self.brand(part, 6.0);
                } else if hovered {
                    self.fill(part, 6.0, BOX_HOVER);
                }
                let color = if *on { WHITE } else { INK };
                match sub {
                    Some(sub) => {
                        let top = part.top + (part.height() - 42.0) / 2.0;
                        self.text(label, Rect::new(part.left, top, part.width(), 24.0), Style::new(15.0).weight(if *on { 600 } else { 400 }).align(Align::Center), color);
                        self.text(sub, Rect::new(part.left, top + 23.0, part.width(), 18.0), Style::new(11.5).align(Align::Center), Color(0xFFFFFF, 0.72));
                    }
                    None => {
                        let size = if part.height() > 32.0 { 14.0 } else { 13.0 };
                        self.text(label, part, Style::new(size).weight(if *on { 600 } else { 400 }).align(Align::Center), color);
                    }
                }
            }
        }

        /// A plain button; not clickable unless `enabled`.
        fn button(&mut self, rect: Rect, label: &str, action: Action, enabled: bool) {
            let hovered = enabled && self.hit(rect, action);
            self.fill(rect, 6.0, if hovered { BOX_HOVER } else { BOX });
            self.outline(rect, 6.0, BORDER);
            self.text(label, rect, Style::new(13.0).align(Align::Center), if enabled { INK } else { FAINT });
        }

        /// A small button with an icon before its label (the head's guide button).
        fn icon_button(&mut self, rect: Rect, label: &str, icon: &Icon, action: Action) {
            let hovered = self.hit(rect, action);
            self.fill(rect, 6.0, if hovered { BOX_HOVER } else { BOX });
            self.outline(rect, 6.0, BORDER);
            self.icon(icon, rect.left + 8.0, rect.top + (rect.height() - 14.0) / 2.0, 14.0, Color(0xFFFFFF, 0.8));
            self.text(label, Rect::new(rect.left + 28.0, rect.top, rect.width() - 34.0, rect.height()), Style::new(12.0), INK);
        }

        /// The button in the brand colour; faded until `enabled`.
        fn primary(&mut self, rect: Rect, label: &str, action: Action, enabled: bool) {
            let hovered = enabled && self.hit(rect, action);
            self.brand(rect, 6.0);
            if hovered {
                self.fill(rect, 6.0, Color(0xFFFFFF, 0.08));
            } else if !enabled {
                self.fill(rect, 6.0, Color(0x0D0807, 0.55));
            }
            self.text(label, rect, Style::new(13.0).weight(600).align(Align::Center), WHITE);
        }

        /// An on/off switch, 40 × 22, at its top-left corner.
        fn toggle(&mut self, x: f32, y: f32, on: bool, action: Action) {
            let rect = Rect::new(x, y, 40.0, 22.0);
            self.hit(rect, action);
            if on {
                self.brand(rect, 11.0);
            } else {
                self.fill(rect, 11.0, TOGGLE_OFF);
            }
            let knob_x = if on { x + 29.0 } else { x + 11.0 };
            self.circle(knob_x, y + 11.0, 8.0, WHITE, 0.0);
        }

        /// A key cap; returns its width.
        fn key(&self, label: &str, x: f32, y: f32) -> f32 {
            let width = self.gfx.text_width(label, Style::new(12.0)) + 14.0;
            let rect = Rect::new(x, y, width, 22.0);
            self.fill(rect, 5.0, BOX);
            self.outline(rect, 5.0, BORDER);
            // The thicker bottom edge of a key.
            self.fill(Rect::new(x + 2.0, y + 21.0, width - 4.0, 1.0), 0.0, BORDER);
            self.text(label, rect, Style::new(12.0).align(Align::Center), INK);
            width
        }
    }

    /// The layout switch's width, in the head's right side.
    const SWITCH_WIDTH: f32 = 360.0;

    fn draw_settings(ctx: &mut Ctx, s: &Settings, check: Check, shortcut_count: usize, learned_count: usize) -> f32 {
        let phonetic = s.layout() == Layout::Phonetic;
        let top = 22.0;

        // The head: logo, name and version on the left, the layout switch on the right.
        ctx.logo(PAD, top, 49.0);
        ctx.text("নুকতা বাংলা", Rect::new(PAD + 63.0, top - 4.0, 300.0, 30.0), Style::new(21.0).weight(700), INK);
        ctx.text(&format!("সেটিংস · ভার্সন {}", bangla_version()), Rect::new(PAD + 63.0, top + 24.0, 300.0, 18.0), Style::new(13.0), DIM);
        let switch_bottom = layout_switch(ctx, s.layout(), SETTINGS_WIDTH - PAD - SWITCH_WIDTH, top - 6.0, SWITCH_WIDTH);
        let y = switch_bottom.max(top + 49.0) + 20.0;

        let full = SETTINGS_WIDTH - 2.0 * PAD;
        let column = (full - GAP) / 2.0;
        let left_width = if phonetic { column } else { full };

        // Left (with Bijoy, the whole width): for both layouts, then the phonetic keys.
        let mut left_y = general_card(ctx, s, PAD, y, left_width);
        left_y = update_card(ctx, s, check, PAD, left_y + GAP, left_width);
        left_y = feedback_card(ctx, s, PAD, left_y + GAP, left_width);
        let mut right_y = y;
        if phonetic {
            left_y = keys_card(ctx, PAD, left_y + GAP, left_width);
            // Right: how phonetic typing behaves.
            let right = PAD + column + GAP;
            right_y = typing_card(ctx, s, right, y, column);
            right_y = list_card(ctx, s, right, right_y + GAP, column);
            right_y = list_display_card(ctx, s, right, right_y + GAP, column);
            right_y = your_data_card(ctx, s, shortcut_count, learned_count, right, right_y + GAP, column);
        }
        let bottom = left_y.max(right_y) + 14.0;
        ctx.text("বদলালে সাথে সাথে সব অ্যাপে কাজ করে", Rect::new(0.0, bottom, SETTINGS_WIDTH, 18.0), Style::new(12.0).align(Align::Center), FAINT);
        // আনইন্সটল: a small underlined link under everything, not a button, so it isn't clicked by
        // mistake.
        let link = "নুকতা বাংলা আনইন্সটল করুন";
        let style = Style::new(12.0);
        let link_width = ctx.gfx.text_width(link, style) + 2.0;
        let link_rect = Rect::new((SETTINGS_WIDTH - link_width) / 2.0, bottom + 26.0, link_width, 18.0);
        let hovered = ctx.hit(link_rect, Action::Uninstall);
        ctx.text(link, link_rect, style.align(Align::Center), if hovered { INK } else { DIM });
        ctx.fill(Rect::new(link_rect.left + 1.0, link_rect.top + 16.0, link_width - 2.0, 1.0), 0.0, Color(0xFFFFFF, if hovered { 0.6 } else { 0.25 }));
        link_rect.top + 18.0 + 18.0
    }

    /// আনইন্সটল করবেন?: what happens, a tick to remove the settings too (off: they stay, and come
    /// back with a new install), বাতিল and the red আনইন্সটল করুন.
    fn draw_uninstall(ctx: &mut Ctx, wipe: bool, failed: bool) -> f32 {
        let (left, width) = (PAD, UNINSTALL_WIDTH - 2.0 * PAD);
        let mut y = 22.0;
        ctx.text("নুকতা বাংলা আনইন্সটল করবেন?", Rect::new(left, y, width, 28.0), Style::new(19.0).weight(700), INK);
        y += 36.0;
        let lead = "কিবোর্ডটা এই কম্পিউটার থেকে সরে যাবে। পরে আবার চাইলে ওয়েবসাইট থেকে নামাতে পারবেন।";
        let style = Style::new(12.5).wrap();
        let height = ctx.height(lead, style, width);
        ctx.text(lead, Rect::new(left, y, width, height), style, DIM);
        y += height + 16.0;

        // The tick, and its label: either one ticks it.
        let label = "আমার সেটিংস আর কিবোর্ড যা শিখেছে, সেগুলোও মুছে দিন";
        let label_style = Style::new(13.0).wrap();
        let label_width = width - 26.0;
        let height = ctx.height(label, label_style, label_width).max(20.0);
        let hovered = ctx.hit(Rect::new(left, y, width, height), Action::UninstallWipe);
        let tick = Rect::new(left, y + 2.0, 16.0, 16.0);
        if wipe {
            ctx.brand(tick, 4.0);
            ctx.icon(&CHECK, tick.left + 2.0, tick.top + 2.0, 12.0, WHITE);
        } else {
            ctx.fill(tick, 4.0, BOX);
            ctx.outline(tick, 4.0, if hovered { DIM } else { FAINT });
        }
        ctx.text(label, Rect::new(left + 26.0, y, label_width, height), label_style, INK);
        y += height + 14.0;

        if failed {
            let message = "আনইন্সটল শুরু হয়নি: Windows-এর অনুমতি লাগে। আবার চেষ্টা করুন।";
            let height = ctx.height(message, style, width);
            ctx.text(message, Rect::new(left, y, width, height), style, ORANGE);
            y += height + 12.0;
        }
        y += 4.0;

        // বাতিল, then the red আনইন্সটল করুন, on the right.
        let (go, cancel) = ("আনইন্সটল করুন", "বাতিল");
        let go_width = ctx.gfx.text_width(go, Style::new(13.0).weight(600)) + 32.0;
        let cancel_width = ctx.gfx.text_width(cancel, Style::new(13.0)) + 32.0;
        let go_rect = Rect::new(left + width - go_width, y, go_width, 34.0);
        let hovered = ctx.hit(go_rect, Action::UninstallConfirm);
        ctx.fill(go_rect, 6.0, RED);
        if hovered {
            ctx.fill(go_rect, 6.0, Color(0xFFFFFF, 0.1));
        }
        ctx.text(go, go_rect, Style::new(13.0).weight(600).align(Align::Center), WHITE);
        ctx.button(Rect::new(go_rect.left - 8.0 - cancel_width, y, cancel_width, 34.0), cancel, Action::UninstallCancel, true);
        y + 34.0 + 22.0
    }

    /// ফোনেটিক / বিজয় in the head, each with its icon; under it the key that switches Bangla on and
    /// off, and the picked layout's guide. Returns its bottom.
    fn layout_switch(ctx: &mut Ctx, layout: Layout, x: f32, y: f32, width: f32) -> f32 {
        let rect = Rect::new(x, y, width, 58.0);
        ctx.fill(rect, 8.0, BOX);
        ctx.outline(rect, 8.0, BORDER);
        let inner = rect.inset(3.0);
        let each = (inner.width() - 3.0) / 2.0;
        // Phonetic first, Bijoy second.
        let choices = [
            (Layout::Phonetic, "ফোনেটিক", "ami → আমি", &LANGUAGES),
            (Layout::Bijoy, "বিজয়", "চেনা বিজয়", &KEYBOARD),
        ];
        for (index, (value, title, sub, icon)) in choices.iter().enumerate() {
            let part = Rect::new(inner.left + index as f32 * (each + 3.0), inner.top, each, inner.height());
            let on = layout == *value;
            let hovered = ctx.hit(part, Action::Layout(*value));
            if on {
                ctx.brand(part, 6.0);
            } else if hovered {
                ctx.fill(part, 6.0, BOX_HOVER);
            }
            // The icon on its tile, brighter on the picked layout.
            let tile = Rect::new(part.left + 8.0, part.top + (part.height() - 34.0) / 2.0, 34.0, 34.0);
            ctx.fill(tile, 8.0, Color(0xFFFFFF, if on { 0.18 } else { 0.06 }));
            ctx.outline(tile, 8.0, if on { Color(0xFFFFFF, 0.22) } else { BORDER });
            ctx.icon(icon, tile.left + 8.0, tile.top + 8.0, 18.0, if on { WHITE } else { INK });
            let text_left = tile.right + 10.0;
            let text_width = part.right - text_left - 6.0;
            let top = part.top + (part.height() - 42.0) / 2.0;
            ctx.text(title, Rect::new(text_left, top, text_width, 24.0), Style::new(15.0).weight(if on { 600 } else { 400 }), if on { WHITE } else { INK });
            ctx.text(sub, Rect::new(text_left, top + 23.0, text_width, 18.0), Style::new(11.5), Color(0xFFFFFF, if on { 0.75 } else { 0.45 }));
        }

        let y = rect.bottom + 8.0;
        let row = 28.0;
        ctx.icon(&POWER, x + 2.0, y + (row - 13.0) / 2.0, 13.0, DIM);
        let label = "বাংলা চালু/বন্ধ:";
        let label_width = ctx.gfx.text_width(label, Style::new(12.0));
        ctx.text(label, Rect::new(x + 21.0, y, label_width + 4.0, row), Style::new(12.0), DIM);
        ctx.key("F12", x + 21.0 + label_width + 8.0, y + (row - 22.0) / 2.0);
        let (guide, action) = match layout {
            Layout::Bijoy => ("কোন বোতামে কী", Action::OpenBijoyLayout),
            Layout::Phonetic => ("কীভাবে লিখবেন", Action::OpenPhoneticGuide),
        };
        let button_width = ctx.gfx.text_width(guide, Style::new(12.0)) + 40.0;
        ctx.icon_button(Rect::new(x + width - button_width, y, button_width, row), guide, &INFO, action);
        y + row
    }

    /// A card's background and border, drawn once its height is known.
    fn card(ctx: &Ctx, x: f32, y: f32, width: f32, height: f32) {
        let rect = Rect::new(x, y, width, height);
        ctx.fill(rect, 10.0, CARD);
        ctx.outline(rect, 10.0, BORDER);
    }

    /// Draws a card around `content`: a measuring pass first finds its height.
    fn with_card(ctx: &mut Ctx, x: f32, y: f32, width: f32, content: impl Fn(&mut Ctx) -> f32) -> f32 {
        let mut measure = Ctx { canvas: None, gfx: ctx.gfx, hover: None, hits: Vec::new(), dy: ctx.dy };
        let bottom = content(&mut measure) + CARD_PAD;
        card(ctx, x, y, width, bottom - y);
        content(ctx);
        bottom
    }

    /// A setting with a switch on its right: its title, with a line under it if `detail`. Returns
    /// its bottom.
    fn toggle_row(ctx: &mut Ctx, inner: f32, inner_width: f32, y: f32, title: &str, detail: Option<&str>, on: bool, action: Action) -> f32 {
        let text_width = inner_width - 56.0;
        match detail {
            Some(detail) => {
                ctx.text(title, Rect::new(inner, y, text_width, 22.0), Style::new(14.0), INK);
                ctx.text(detail, Rect::new(inner, y + 22.0, text_width, 20.0), Style::new(12.5), DIM);
                ctx.toggle(inner + inner_width - 40.0, y + 10.0, on, action);
                y + 42.0
            }
            None => {
                ctx.text(title, Rect::new(inner, y, text_width, 24.0), Style::new(14.0), INK);
                ctx.toggle(inner + inner_width - 40.0, y + 1.0, on, action);
                y + 24.0
            }
        }
    }

    /// The line between two settings in a card. Returns where the next one starts.
    fn divider(ctx: &Ctx, inner: f32, inner_width: f32, y: f32) -> f32 {
        ctx.fill(Rect::new(inner, y, inner_width, 1.0), 0.0, BORDER);
        y + 10.0
    }

    /// Greys a card out: shown, but not for changing (the phonetic list's cards, with phonetic-only).
    fn grey_out(ctx: &Ctx, x: f32, y: f32, width: f32, bottom: f32) {
        ctx.fill(Rect::new(x, y, width, bottom - y), 10.0, Color(0x161110, 0.62));
    }

    /// সাধারণ সেটিংস, for both layouts.
    fn general_card(ctx: &mut Ctx, s: &Settings, x: f32, y: f32, width: f32) -> f32 {
        let sound = s.toggle_sound();
        with_card(ctx, x, y, width, |ctx| {
            let inner = x + CARD_PAD;
            let inner_width = width - 2.0 * CARD_PAD;
            let y = ctx.heading(&SLIDERS, "সাধারণ সেটিংস", inner, y + CARD_PAD, inner_width);
            toggle_row(ctx, inner, inner_width, y, "চালু/বন্ধের শব্দ", Some("বাংলা চালু বা বন্ধ হলে টুং করে বাজে"), sound, Action::ToggleSound)
        })
    }

    fn typing_card(ctx: &mut Ctx, s: &Settings, x: f32, y: f32, width: f32) -> f32 {
        let mode = s.typing_mode();
        let colon = s.colon_is_bisarga();
        with_card(ctx, x, y, width, |ctx| {
            let inner = x + CARD_PAD;
            let inner_width = width - 2.0 * CARD_PAD;
            let mut y = ctx.heading(&TYPE, "লেখার ধরন", inner, y + CARD_PAD, inner_width);
            for (index, (value, title, detail)) in MODES.iter().enumerate() {
                let text_left = inner + 14.0 + 16.0 + 12.0;
                let text_width = inner_width - (text_left - inner) - 14.0;
                let detail_style = Style::new(12.5).wrap();
                let detail_height = ctx.height(detail, detail_style, text_width);
                let rect = Rect::new(inner, y, inner_width, 12.0 + 22.0 + 3.0 + detail_height + 12.0);
                let on = mode == *value;
                let hovered = ctx.hit(rect, Action::Mode(*value));
                ctx.fill(rect, 8.0, if on { MODE_ON } else if hovered { BOX_HOVER } else { BOX });
                ctx.outline(rect, 8.0, if on { ORANGE } else { BORDER });
                // The radio button.
                let (cx, cy) = (inner + 14.0 + 8.0, y + 12.0 + 11.0);
                ctx.circle(cx, cy, 7.25, if on { ORANGE } else { FAINT }, 1.5);
                if on {
                    ctx.circle(cx, cy, 4.0, ORANGE, 0.0);
                }
                let title_style = Style::new(14.5).weight(600);
                ctx.text(title, Rect::new(text_left, y + 10.0, text_width, 24.0), title_style, INK);
                if index == 0 {
                    let after = ctx.gfx.text_width(title, title_style) + 8.0;
                    ctx.text("পরামর্শ", Rect::new(text_left + after, y + 11.0, 120.0, 24.0), Style::new(12.0), ORANGE);
                }
                ctx.text(detail, Rect::new(text_left, y + 12.0 + 22.0 + 3.0, text_width, detail_height), detail_style, DIM);
                y = rect.bottom + 8.0;
            }

            // What : types.
            y += 4.0;
            ctx.fill(Rect::new(inner, y, inner_width, 1.0), 0.0, BORDER);
            y += 13.0;
            let seg_width = 190.0;
            let label_width = inner_width - seg_width - 16.0;
            let detail = "দুঃখ-র মতো শব্দ লিস্টে সবসময় পাবেন।";
            let detail_style = Style::new(12.5).wrap();
            let detail_height = ctx.height(detail, detail_style, label_width);
            ctx.text(": চাপলে কী বসবে", Rect::new(inner, y, label_width, 22.0), Style::new(14.0), INK);
            ctx.text(detail, Rect::new(inner, y + 24.0, label_width, detail_height), detail_style, DIM);
            let block = 24.0 + detail_height;
            ctx.segments(
                Rect::new(inner + inner_width - seg_width, y + (block - 36.0) / 2.0, seg_width, 36.0),
                &[("কোলন  :", None, Action::Colon(false), !colon), ("বিসর্গ  দুঃ", None, Action::Colon(true), colon)],
            );
            y + block
        })
    }

    /// শব্দের লিস্ট: what the list offers. Phonetic-only has no list, so these don't apply to it.
    fn list_card(ctx: &mut Ctx, s: &Settings, x: f32, y: f32, width: f32) -> f32 {
        let enabled = s.typing_mode() != TypingMode::PhoneticOnly;
        let toggles = [
            ("অটোকারেক্ট", "ভুল বানান ঠিক করে দেখায়", s.autocorrect(), Action::Autocorrect),
            ("ইমোজি", "হাসি → 😄", s.emoji(), Action::Emoji),
            ("ইংরেজি শব্দ", "ইংরেজিটাও লিস্টে থাকে: ami", s.english_word(), Action::EnglishWord),
        ];
        let bottom = with_card(ctx, x, y, width, |ctx| {
            let inner = x + CARD_PAD;
            let inner_width = width - 2.0 * CARD_PAD;
            let mut y = ctx.heading(&LIST, "শব্দের লিস্ট", inner, y + CARD_PAD, inner_width);
            let hits_before = ctx.hits.len();
            for (index, (title, detail, on, action)) in toggles.iter().enumerate() {
                if index > 0 {
                    y = divider(ctx, inner, inner_width, y);
                }
                y = toggle_row(ctx, inner, inner_width, y, title, Some(detail), *on, *action) + 10.0;
            }
            if !enabled {
                ctx.hits.truncate(hits_before);
            }
            y - 10.0
        });
        if !enabled {
            grey_out(ctx, x, y, width, bottom);
        }
        bottom
    }

    /// লিস্ট দেখানো: where the list shows and how it is laid out.
    fn list_display_card(ctx: &mut Ctx, s: &Settings, x: f32, y: f32, width: f32) -> f32 {
        let enabled = s.typing_mode() != TypingMode::PhoneticOnly;
        let position = s.popup_position();
        let direction = s.popup_direction();
        let bottom = with_card(ctx, x, y, width, |ctx| {
            let inner = x + CARD_PAD;
            let inner_width = width - 2.0 * CARD_PAD;
            let mut y = ctx.heading(&PANELS, "লিস্ট দেখানো", inner, y + CARD_PAD, inner_width);
            let hits_before = ctx.hits.len();
            let seg_width = 190.0;
            let rows: [(&str, [(&str, Option<&str>, Action, bool); 2]); 2] = [
                ("লিস্টের জায়গা", [
                    ("লেখার নিচে", None, Action::Position(PopupPosition::Below), position == PopupPosition::Below),
                    ("লেখার উপরে", None, Action::Position(PopupPosition::Above), position == PopupPosition::Above),
                ]),
                ("লিস্ট সাজানো", [
                    ("উপর-নিচে", None, Action::Direction(PopupDirection::Vertical), direction == PopupDirection::Vertical),
                    ("পাশাপাশি", None, Action::Direction(PopupDirection::Horizontal), direction == PopupDirection::Horizontal),
                ]),
            ];
            for (index, (label, choices)) in rows.iter().enumerate() {
                if index > 0 {
                    y = divider(ctx, inner, inner_width, y);
                }
                ctx.text(label, Rect::new(inner, y, inner_width - seg_width - 16.0, 36.0), Style::new(14.0), INK);
                ctx.segments(Rect::new(inner + inner_width - seg_width, y, seg_width, 36.0), choices);
                y += 36.0 + 10.0;
            }
            if !enabled {
                ctx.hits.truncate(hits_before);
            }
            y - 10.0
        });
        if !enabled {
            grey_out(ctx, x, y, width, bottom);
        }
        bottom
    }

    /// শর্টকাট ও ডাটা: the user's shortcuts and what the keyboard learned, each with its own window.
    fn your_data_card(ctx: &mut Ctx, s: &Settings, shortcut_count: usize, learned_count: usize, x: f32, y: f32, width: f32) -> f32 {
        // Both come from typing with a list: not in phonetic-only.
        let enabled = s.typing_mode() != TypingMode::PhoneticOnly;
        let count = |n: usize, none: &str, some: &str| {
            if n == 0 { none.to_owned() } else { format!("{}{some}", update::bangla_digits(&n.to_string())) }
        };
        let parts = [
            (
                &ZAP,
                "আপনার শর্টকাট করা শব্দ",
                format!("ছোট করে লিখলে পুরোটা আসে: asw → আসসালামু আলাইকুম। {}", count(shortcut_count, "এখনো একটাও নেই।", "টা আছে।")),
                "যোগ করুন…",
                Action::OpenShortcuts,
            ),
            (
                &SPARKLES,
                "কিবোর্ড যা শিখেছে",
                format!("নতুন শব্দ দুবার লিখলে মনে রাখে: raf → রাফসান। {}", count(learned_count, "এখনো কিছু শেখেনি।", "টা শিখেছে।")),
                "দেখুন…",
                Action::OpenLearned,
            ),
        ];
        let bottom = with_card(ctx, x, y, width, |ctx| {
            let inner = x + CARD_PAD;
            let inner_width = width - 2.0 * CARD_PAD;
            let mut y = ctx.heading(&BOOK, "শর্টকাট ও ডাটা", inner, y + CARD_PAD, inner_width);
            for (index, (icon, title, summary, label, action)) in parts.iter().enumerate() {
                if index > 0 {
                    y = divider(ctx, inner, inner_width, y + 12.0) + 2.0;
                }
                ctx.icon(icon, inner, y + 4.0, 14.0, Color(0xFFFFFF, 0.75));
                ctx.text(title, Rect::new(inner + 20.0, y, inner_width - 20.0, 22.0), Style::new(14.0), INK);
                y += 22.0 + 4.0;
                let button_width = ctx.gfx.text_width(label, Style::new(13.0)) + 28.0;
                let text_width = inner_width - button_width - 16.0;
                let style = Style::new(12.5).wrap();
                let height = ctx.height(summary, style, text_width);
                let row = height.max(34.0);
                ctx.text(summary, Rect::new(inner, y + (row - height) / 2.0, text_width, height), style, DIM);
                let button = Rect::new(inner + inner_width - button_width, y + (row - 34.0) / 2.0, button_width, 34.0);
                ctx.button(button, label, *action, enabled);
                y += row;
            }
            y
        });
        if !enabled {
            grey_out(ctx, x, y, width, bottom);
        }
        bottom
    }

    /// দরকারি শর্টকাট: the keys, to read (phonetic only).
    fn keys_card(ctx: &mut Ctx, x: f32, y: f32, width: f32) -> f32 {
        // Keys, with "বা" / "থেকে" / "+" between them.
        type Row = (&'static [&'static str], &'static str);
        const ROWS: [Row; 7] = [
            (&["F12"], "বাংলা চালু বা বন্ধ"),
            (&["Space"], "শব্দ বসে, সাথে স্পেস"),
            (&["Enter"], "শব্দ বসে, লাইন বদলায় না"),
            (&["↑", "↓", "বা", "Tab"], "অন্য শব্দে যায়"),
            (&["1", "থেকে", "9"], "ওই নম্বরের শব্দ বসে"),
            (&["Esc"], "লেখাটা বাতিল"),
            (&["Ctrl", "+", "Backspace"], "পুরো শব্দ মোছে"),
        ];
        with_card(ctx, x, y, width, |ctx| {
            let inner = x + CARD_PAD;
            let inner_width = width - 2.0 * CARD_PAD;
            let mut y = ctx.heading(&COMMAND, "দরকারি শর্টকাট", inner, y + CARD_PAD, inner_width);
            let keys_width = 150.0;
            let joiners = ["বা", "থেকে", "+"];
            for (keys, meaning) in ROWS {
                // Right-aligned in the keys column: measure first.
                let widths: Vec<f32> = keys
                    .iter()
                    .map(|k| {
                        if joiners.contains(k) {
                            ctx.gfx.text_width(k, Style::new(11.5)) + 6.0
                        } else {
                            ctx.gfx.text_width(k, Style::new(12.0)) + 14.0
                        }
                    })
                    .collect();
                let total: f32 = widths.iter().sum::<f32>() + 4.0 * (keys.len() as f32 - 1.0);
                let mut kx = inner + keys_width - total;
                for (key, w) in keys.iter().zip(&widths) {
                    if joiners.contains(key) {
                        ctx.text(key, Rect::new(kx, y, *w, 22.0), Style::new(11.5).align(Align::Center), DIM);
                    } else {
                        ctx.key(key, kx, y);
                    }
                    kx += w + 4.0;
                }
                ctx.text(meaning, Rect::new(inner + keys_width + 14.0, y, inner_width - keys_width - 14.0, 22.0), Style::new(13.0), Color(0xFFFFFF, 0.78));
                y += 22.0 + 9.0;
            }
            y - 9.0
        })
    }

    fn update_card(ctx: &mut Ctx, s: &Settings, check: Check, x: f32, y: f32, width: f32) -> f32 {
        let auto = s.auto_update_check();
        with_card(ctx, x, y, width, |ctx| {
            let inner = x + CARD_PAD;
            let inner_width = width - 2.0 * CARD_PAD;
            let y = ctx.heading(&REFRESH, "আপডেট", inner, y + CARD_PAD, inner_width);
            let y = toggle_row(ctx, inner, inner_width, y, "অটোমেটিক আপডেট", None, auto, Action::AutoUpdate) + 12.0;
            let y = divider(ctx, inner, inner_width, y);
            check_row(ctx, check, inner, y, inner_width)
        })
    }

    /// The website's privacy page (ব্যবহারের ডাটা পাঠান: what is sent).
    const PRIVACY_URL: &str = "https://www.nuktasolutions.com/nukta-bangla-keyboard/privacy";

    /// সমস্যা বা মতামত: মতামত দিন opens the website's feedback form; and the usage statistics
    /// switch, with the privacy policy.
    fn feedback_card(ctx: &mut Ctx, s: &Settings, x: f32, y: f32, width: f32) -> f32 {
        let stats = s.send_usage_stats();
        with_card(ctx, x, y, width, |ctx| {
            let inner = x + CARD_PAD;
            let inner_width = width - 2.0 * CARD_PAD;
            let y = ctx.heading(&MESSAGE, "সমস্যা বা মতামত", inner, y + CARD_PAD, inner_width);
            let summary = "সমস্যা বা পরামর্শ থাকলে আমাদের জানান।";
            let label = "মতামত দিন";
            let button_width = ctx.gfx.text_width(label, Style::new(13.0)) + 32.0;
            let text_width = inner_width - button_width - 16.0;
            let style = Style::new(12.5).wrap();
            let height = ctx.height(summary, style, text_width);
            let row = height.max(34.0);
            ctx.text(summary, Rect::new(inner, y + (row - height) / 2.0, text_width, height), style, DIM);
            let button = Rect::new(inner + inner_width - button_width, y + (row - 34.0) / 2.0, button_width, 34.0);
            ctx.button(button, label, Action::Feedback, true);
            let y = divider(ctx, inner, inner_width, y + row + 12.0);

            // The usage switch (crate::usage), what it is for, and the privacy policy as an
            // underlined link on a line of its own.
            let text_width = inner_width - 56.0;
            ctx.text("কিবোর্ড উন্নত করতে সাহায্য করুন", Rect::new(inner, y, text_width, 22.0), Style::new(14.0), INK);
            let detail = "ক্র্যাশ রিপোর্ট, ব্যবহারের পরিসংখ্যান চালু থাকলে কিবোর্ডটিকে আরও উন্নত করা যায়।";
            let link = "প্রাইভেসি পলিসি";
            let line = Style::new(12.5);
            let detail_style = line.wrap();
            let detail_height = ctx.height(detail, detail_style, text_width);
            let link_width = ctx.gfx.text_width(link, line) + 2.0;
            ctx.text(detail, Rect::new(inner, y + 22.0, text_width, detail_height), detail_style, DIM);
            let (link_x, link_y) = (inner, y + 24.0 + detail_height);
            let link_rect = Rect::new(link_x, link_y, link_width, 20.0);
            let hovered = ctx.hit(link_rect, Action::Privacy);
            ctx.text(link, link_rect, line, INK);
            ctx.fill(Rect::new(link_x, link_y + 17.0, link_width - 2.0, 1.0), 0.0, Color(0xFFFFFF, if hovered { 0.85 } else { 0.4 }));
            let block = link_y + 20.0 - y;
            ctx.toggle(inner + inner_width - 40.0, y + (block - 22.0) / 2.0, stats, Action::UsageStats);
            y + block
        })
    }

    /// The feedback form, told this keyboard's version and system. Nothing else goes in the link
    /// (docs/usage-stats-plan.md, ঙ).
    fn feedback_url() -> String {
        format!("https://www.nuktasolutions.com/nukta-bangla-keyboard/feedback?v={}&os=windows", update::CURRENT)
    }

    /// What "এখনই দেখুন" last found, with the button beside it (in the update card and in About).
    /// Returns its bottom.
    fn check_row(ctx: &mut Ctx, check: Check, inner: f32, y: f32, inner_width: f32) -> f32 {
        let (status, color) = match check {
            Check::Idle => (format!("এখন ভার্সন {}", bangla_version()), DIM),
            Check::Checking => ("দেখা হচ্ছে…".to_owned(), DIM),
            Check::Latest => ("এটাই নতুন ভার্সন।".to_owned(), INK),
            Check::Found => ("নতুন ভার্সন এসেছে।".to_owned(), ORANGE),
            Check::Failed => ("দেখা গেল না। ইন্টারনেট চালু করে আবার চেষ্টা করুন।".to_owned(), DIM),
        };
        let label = "এখনই দেখুন";
        let button_width = ctx.gfx.text_width(label, Style::new(13.0)) + 32.0;
        let status_width = inner_width - button_width - 16.0;
        let status_style = Style::new(12.5).wrap();
        let status_height = ctx.height(&status, status_style, status_width);
        let row = status_height.max(34.0);
        ctx.text(&status, Rect::new(inner, y + (row - status_height) / 2.0, status_width, status_height), status_style, color);
        ctx.button(Rect::new(inner + inner_width - button_width, y + (row - 34.0) / 2.0, button_width, 34.0), label, Action::CheckNow, check != Check::Checking);
        y + row
    }

    // MARK: Update dialog (update-preview.html)

    /// `ready`: the buttons answer (a second after the dialog opened).
    fn draw_update(ctx: &mut Ctx, release: Option<&Release>, ready: bool, download: Download) -> f32 {
        let Some(release) = release else { return 200.0 };
        let w = UPDATE_WIDTH;
        let pad = 26.0;
        let mut y = 26.0;

        // The head: logo, and from which version to which.
        if let Some(c) = ctx.canvas {
            c.glow(pad + 31.0, y + 23.5, 56.0, Color(0xE87A1E, 0.28));
            c.logo(pad, y, 62.0);
        }
        let text_left = pad + 62.0 + 16.0;
        let text_width = w - text_left - pad;
        ctx.text("নতুন ভার্সন এসেছে", Rect::new(text_left, y - 1.0, text_width, 28.0), Style::new(19.0).weight(700), INK);
        let yours = format!("আপনার: {}", bangla_version());
        let yours_width = ctx.gfx.text_width(&yours, Style::new(13.0));
        ctx.text(&yours, Rect::new(text_left, y + 27.0, yours_width + 2.0, 20.0), Style::new(13.0), DIM);
        let arrow_x = text_left + yours_width + 8.0;
        ctx.text("→", Rect::new(arrow_x, y + 27.0, 16.0, 20.0), Style::new(13.0), DIM);
        let new = format!("নতুন: {}", update::bangla_digits(&release.version));
        let new_x = arrow_x + 16.0 + 8.0;
        ctx.text(&new, Rect::new(new_x, y + 27.0, w - pad - new_x, 20.0), Style::new(13.0).weight(600), ORANGE);
        y += 47.0;

        // What's new: the release's bullet lines.
        if !release.notes.is_empty() {
            y += 20.0;
            let card_width = w - 2.0 * pad;
            let inner = pad + 14.0;
            let inner_width = card_width - 28.0;
            let note_style = Style::new(13.0).wrap();
            let heights: Vec<f32> = release.notes.iter().map(|note| ctx.height(note, note_style, inner_width - 14.0)).collect();
            let notes_height = heights.iter().sum::<f32>() + 4.0 * (heights.len() as f32 - 1.0);
            let card_height = 12.0 + 20.0 + 6.0 + notes_height + 10.0 + 18.0 + 12.0;
            card(ctx, pad, y, card_width, card_height);
            ctx.text("নতুন যা আছে", Rect::new(inner, y + 12.0, inner_width, 20.0), Style::new(12.0).weight(600), ORANGE);
            let mut row = y + 12.0 + 20.0 + 6.0;
            for (note, height) in release.notes.iter().zip(&heights) {
                ctx.text("•", Rect::new(inner, row, 14.0, 20.0), Style::new(13.0), DIM);
                ctx.text(note, Rect::new(inner + 14.0, row, inner_width - 14.0, *height), note_style, INK);
                row += height + 4.0;
            }
            row += 6.0;
            let more = "সব পরিবর্তন দেখুন";
            let more_width = ctx.gfx.text_width(more, Style::new(12.0));
            let hovered = ctx.hit(Rect::new(inner, row, more_width, 18.0), Action::ReleasePage);
            let color = if hovered { INK } else { DIM };
            ctx.text(more, Rect::new(inner, row, more_width + 2.0, 18.0), Style::new(12.0), color);
            ctx.fill(Rect::new(inner, row + 17.0, more_width, 1.0), 0.0, if hovered { INK } else { FAINT });
            y += card_height;
        }

        // Why the last ডাউনলোড didn't finish.
        let problem = match download {
            Download::Failed => Some("ডাউনলোড করা গেল না। ইন্টারনেট সংযোগ দেখে আবার চেষ্টা করুন।"),
            Download::NotStarted => Some("ইনস্টলার চালু হয়নি। আবার চেষ্টা করলে Windows অনুমতি চাইবে: Yes চাপুন।"),
            _ => None,
        };
        if let Some(problem) = problem {
            y += 16.0;
            let style = Style::new(12.5).wrap();
            let height = ctx.height(problem, style, w - 2.0 * pad);
            ctx.text(problem, Rect::new(pad, y, w - 2.0 * pad, height), style, ORANGE);
            y += height;
        }

        y += 20.0;
        let right = w - pad;
        if let Download::Downloading(done) = download {
            // The progress bar, with বাতিল (which closes the dialog) beside it.
            let cancel = "বাতিল";
            let cancel_width = ctx.gfx.text_width(cancel, Style::new(13.0)) + 28.0;
            ctx.button(Rect::new(right - cancel_width, y, cancel_width, 34.0), cancel, Action::Later, true);
            let bar_width = w - 2.0 * pad - cancel_width - 16.0;
            let label = match done {
                Some(done) => format!("ডাউনলোড হচ্ছে… {}%", update::bangla_digits(&(done / 10).to_string())),
                None => "ডাউনলোড হচ্ছে…".to_owned(),
            };
            ctx.text(&label, Rect::new(pad, y - 1.0, bar_width, 18.0), Style::new(12.5), DIM);
            let track = Rect::new(pad, y + 23.0, bar_width, 6.0);
            ctx.fill(track, 3.0, BOX);
            let fraction = done.map_or(0.15, |done| f32::from(done.min(1000)) / 1000.0);
            if fraction > 0.0 {
                ctx.brand(Rect::new(pad, y + 23.0, (bar_width * fraction).max(6.0), 6.0), 3.0);
            }
            return y + 34.0 + 22.0;
        }

        // The buttons. None is the default: Enter and Space press nothing here.
        let skip = "এই ভার্সন বাদ দিন";
        let skip_width = ctx.gfx.text_width(skip, Style::new(13.0)) + 8.0;
        let hovered = ready && ctx.hit(Rect::new(pad - 4.0, y, skip_width, 34.0), Action::Skip);
        ctx.text(skip, Rect::new(pad, y, skip_width, 34.0), Style::new(13.0), if hovered { INK } else { DIM });
        let label = if problem.is_some() { "আবার চেষ্টা" } else { "ডাউনলোড" };
        let download_width = ctx.gfx.text_width(label, Style::new(13.0).weight(600)) + 36.0;
        let later = "পরে";
        let later_width = ctx.gfx.text_width(later, Style::new(13.0)) + 28.0;
        ctx.primary(Rect::new(right - download_width, y, download_width, 34.0), label, Action::Download, ready);
        ctx.button(Rect::new(right - download_width - 8.0 - later_width, y, later_width, 34.0), later, Action::Later, ready);
        y + 34.0 + 22.0
    }

    // MARK: About (about-preview.html)

    fn draw_about(ctx: &mut Ctx, check: Check) -> f32 {
        let w = ABOUT_WIDTH;
        let center = w / 2.0;
        let mut y = 28.0 + 26.0;
        if let Some(c) = ctx.canvas {
            c.glow(center, y + 35.0, 95.0, Color(0xE87A1E, 0.28));
            c.logo(center - 46.0, y, 92.0);
        }
        y += 70.0 + 16.0;
        ctx.text("নুকতা বাংলা", Rect::new(0.0, y, w, 34.0), Style::new(24.0).weight(700).align(Align::Center), INK);
        y += 34.0;
        ctx.text(&format!("ভার্সন {}", bangla_version()), Rect::new(0.0, y, w, 20.0), Style::new(13.0).align(Align::Center), DIM);
        y += 20.0 + 14.0;
        let tagline = "বিজয় লেআউট আর ফোনেটিক টাইপিং, ইউনিকোডে। সব অ্যাপে, একই নিয়মে।";
        let style = Style::new(14.0).align(Align::Center).wrap();
        let height = ctx.height(tagline, style, 300.0);
        ctx.text(tagline, Rect::new(center - 150.0, y, 300.0, height), style, INK);
        y += height + 12.0;

        // Windows · macOS · Linux.
        let chips = ["Windows", "macOS", "Linux"];
        let widths: Vec<f32> = chips.iter().map(|c| ctx.gfx.text_width(c, Style::new(12.0)) + 20.0).collect();
        let total: f32 = widths.iter().sum::<f32>() + 6.0 * (chips.len() as f32 - 1.0);
        let mut x = center - total / 2.0;
        for (chip, width) in chips.iter().zip(&widths) {
            let rect = Rect::new(x, y, *width, 24.0);
            ctx.fill(rect, 12.0, BOX);
            ctx.outline(rect, 12.0, BORDER);
            ctx.text(chip, rect, Style::new(12.0).align(Align::Center), INK);
            x += width + 6.0;
        }
        y += 24.0 + 22.0;
        let left = 28.0;
        let card_width = w - 2.0 * left;

        // Updates: "এখনই দেখুন" right here (the daily check's switch stays in সেটিংস).
        y = with_card(ctx, left, y, card_width, |ctx| {
            let inner = left + 14.0;
            let inner_width = card_width - 28.0;
            ctx.text("আপডেট", Rect::new(inner, y + 10.0, inner_width, 20.0), Style::new(12.0).weight(600), ORANGE);
            check_row(ctx, check, inner, y + 12.0 + 20.0 + 6.0, inner_width) - 4.0
        });
        y += 12.0;

        // Credits.
        let credits = [
            ("ফোনেটিক ইঞ্জিন", "riti · OpenBangla", "Mozilla Public License 2.0"),
            ("বাংলা ফন্ট", "Noto Serif Bengali · Google", "SIL Open Font License 1.1"),
        ];
        let card_height = 12.0 + 20.0 + credits.len() as f32 * 40.0 + 6.0;
        card(ctx, left, y, card_width, card_height);
        let inner = left + 14.0;
        let inner_width = card_width - 28.0;
        ctx.text("কৃতজ্ঞতা", Rect::new(inner, y + 10.0, inner_width, 20.0), Style::new(12.0).weight(600), ORANGE);
        let mut row = y + 12.0 + 20.0;
        for (index, (what, who, licence)) in credits.iter().enumerate() {
            if index > 0 {
                ctx.fill(Rect::new(inner, row, inner_width, 1.0), 0.0, BORDER);
            }
            ctx.text(what, Rect::new(inner, row + 4.0, inner_width, 20.0), Style::new(13.0), DIM);
            ctx.text(who, Rect::new(inner, row + 4.0, inner_width, 20.0), Style::new(13.0).align(Align::Right), INK);
            ctx.text(licence, Rect::new(inner, row + 22.0, inner_width, 16.0), Style::new(11.5).align(Align::Right), FAINT);
            row += 40.0;
        }
        y += card_height + 18.0;
        ctx.text("© ২০২৬ Nukta Solutions", Rect::new(0.0, y, w, 18.0), Style::new(12.0).align(Align::Center), FAINT);
        y + 18.0 + 24.0
    }

    // MARK: Changes

    fn act(action: Action) {
        match action {
            Action::CheckNow => return check_now(),
            Action::Feedback => return open_url(&feedback_url()),
            Action::Privacy => return open_url(PRIVACY_URL),
            Action::OpenShortcuts => return run_self("--shortcuts"),
            Action::OpenBijoyLayout => return run_self("--bijoy-layout"),
            Action::OpenPhoneticGuide => return run_self("--phonetic-guide"),
            Action::SaveShortcut => return shortcuts::save(),
            Action::EditShortcut(index) => return shortcuts::edit(index),
            Action::RemoveShortcut(index) => return shortcuts::remove(index),
            Action::OpenLearned => return run_self("--learned"),
            Action::ForgetLearned(index) => return learned::forget_word(index),
            Action::ForgetAll => return learned::forget_all(),
            Action::KeepMyShortcuts => return learned::resolve(false),
            Action::TakeFileShortcuts => return learned::resolve(true),
            Action::ExportLearned | Action::ImportLearned => {
                if let Some(window) = with_app(|app| app.window) {
                    if action == Action::ExportLearned { learned::export(window) } else { learned::import(window) }
                }
                return;
            }
            Action::Download | Action::Later | Action::Skip | Action::ReleasePage => return update_choice(action),
            Action::Uninstall => return run_self("--uninstall"),
            Action::UninstallConfirm => return start_uninstall(),
            Action::UninstallCancel => {
                if let Some(window) = with_app(|app| app.window) {
                    unsafe {
                        let _ = DestroyWindow(window);
                    }
                }
                return;
            }
            Action::UninstallWipe => {
                with_app(|app| app.wipe = !app.wipe);
                return refresh();
            }
            _ => {}
        }
        with_app(|app| {
            let s = &mut app.settings;
            match action {
                Action::Layout(layout) => s.set_layout(layout),
                Action::Mode(mode) => s.set_typing_mode(mode),
                Action::Colon(bisarga) => s.set_colon_is_bisarga(bisarga),
                Action::ToggleSound => {
                    let on = s.toggle_sound();
                    s.set_toggle_sound(!on)
                }
                Action::Autocorrect => {
                    let on = s.autocorrect();
                    s.set_autocorrect(!on)
                }
                Action::Emoji => {
                    let on = s.emoji();
                    s.set_emoji(!on)
                }
                Action::EnglishWord => {
                    let on = s.english_word();
                    s.set_english_word(!on)
                }
                Action::Position(position) => s.set_popup_position(position),
                Action::Direction(direction) => s.set_popup_direction(direction),
                Action::UsageStats => {
                    let on = s.send_usage_stats();
                    s.set_send_usage_stats(!on)
                }
                Action::AutoUpdate => {
                    let on = s.auto_update_check();
                    s.set_auto_update_check(!on)
                }
                _ => {}
            }
        });
        refresh();
    }

    /// Starts this program again with `argument` (`--update`, `--shortcuts`): another window.
    fn run_self(argument: &str) {
        if let Ok(this) = std::env::current_exe() {
            let (program, argument) = (wide(&this.to_string_lossy()), wide(argument));
            unsafe {
                ShellExecuteW(None, w!("open"), PCWSTR(program.as_ptr()), PCWSTR(argument.as_ptr()), PCWSTR::null(), SW_SHOWNORMAL);
            }
        }
    }

    /// আনইন্সটল করুন: leaves the marker if the settings go too, runs Windows' uninstaller without
    /// its own question (`/SILENT`; it asks for Windows' permission), and closes every window of
    /// ours so nothing of the program is in use. If the uninstaller didn't start, says so.
    fn start_uninstall() {
        let wipe = with_app(|app| app.wipe).unwrap_or(false);
        let marker = win::data_directory().join(WIPE_MARKER);
        if wipe {
            let _ = std::fs::write(&marker, b"");
        } else {
            let _ = std::fs::remove_file(&marker);
        }
        let started = uninstaller().is_some_and(|path| {
            let path = wide(&path.to_string_lossy());
            // ShellExecute's success is any value above 32.
            unsafe { ShellExecuteW(None, w!("open"), PCWSTR(path.as_ptr()), w!("/SILENT"), PCWSTR::null(), SW_SHOWNORMAL) }.0 as isize > 32
        });
        if !started {
            let _ = std::fs::remove_file(&marker);
            with_app(|app| app.uninstall_failed = true);
            return refresh();
        }
        for class in ALL_CLASSES {
            unsafe {
                if let Ok(window) = FindWindowW(class, None) {
                    let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    /// Inno Setup's uninstaller beside this program: unins000.exe, or the newest unins*.exe.
    fn uninstaller() -> Option<std::path::PathBuf> {
        let folder = std::env::current_exe().ok()?.parent()?.to_path_buf();
        let first = folder.join("unins000.exe");
        if first.exists() {
            return Some(first);
        }
        let mut found: Vec<_> = std::fs::read_dir(&folder)
            .ok()?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| {
                let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                name.starts_with("unins") && name.ends_with(".exe")
            })
            .collect();
        found.sort();
        found.pop()
    }

    /// `--uninstalled`, run by the uninstaller before it removes the files: the uninstall signal
    /// (`usage::send_uninstall`), only while ব্যবহারের ডাটা is on, waited for 8 seconds at most so
    /// an uninstall without internet isn't held up.
    fn uninstalled() {
        let directory = win::data_directory();
        if !Settings::new(&directory).send_usage_stats() {
            return;
        }
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            nukta_bangla::usage::send_uninstall(&directory);
            let _ = done.send(());
        });
        let _ = wait.recv_timeout(Duration::from_secs(8));
    }

    fn open_url(url: &str) {
        let url = wide(url);
        unsafe {
            ShellExecuteW(None, w!("open"), PCWSTR(url.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        }
    }

    /// "এখনই দেখুন": asks GitHub now, whatever the daily check last did; the answer comes back as
    /// `WM_CHECKED`.
    fn check_now() {
        let Some(window) = with_app(|app| {
            (app.check != Check::Checking).then(|| {
                app.check = Check::Checking;
                app.window
            })
        })
        .flatten() else {
            return;
        };
        refresh();
        let target = window.0 as isize;
        std::thread::spawn(move || {
            let check = match update::fetch_latest() {
                Some(release) => {
                    let newer = update::is_newer(&release.version, update::CURRENT);
                    let mut state = update::State::load(&win::data_directory());
                    state.record(release, update::now());
                    state.save();
                    if newer { Check::Found } else { Check::Latest }
                }
                None => Check::Failed,
            };
            unsafe {
                let _ = PostMessageW(Some(HWND(target as *mut _)), WM_CHECKED, WPARAM(check.code()), LPARAM(0));
            }
        });
    }

    /// The answer to "এখনই দেখুন". A new version opens the update dialog, even one skipped before:
    /// the user asked.
    fn checked(check: Check) {
        with_app(|app| app.check = check);
        refresh();
        if check == Check::Found {
            run_self("--update");
        }
    }

    /// A button in the update dialog. পরে and বাদ দিন close it; ডাউনলোড closes it once the installer
    /// is running.
    fn update_choice(action: Action) {
        let Some((window, release, download)) = with_app(|app| (app.window, app.release.clone(), app.download)) else { return };
        let Some(release) = release else { return };
        let mut state = update::State::load(&win::data_directory());
        match action {
            Action::ReleasePage => return open_url(&release.url),
            Action::Download if matches!(download, Download::Downloading(_)) => return,
            // Already downloaded: only the installer needs starting again.
            Action::Download if download == Download::NotStarted && update::installer_path(&release).exists() => {
                return run_installer(&release);
            }
            Action::Download if release.download.is_some() => return start_download(window, release),
            // No installer in this release: its page has what there is.
            Action::Download => open_url(&release.url),
            Action::Skip => state.skip(&release.version),
            _ => {}
        }
        // Asked again in a day, in case it wasn't installed.
        state.mark_shown(update::now());
        state.save();
        unsafe {
            let _ = DestroyWindow(window);
        }
    }

    /// Fetches the installer off the UI thread; the bar follows `WM_PROGRESS`, and `WM_DOWNLOADED`
    /// says when it is done.
    fn start_download(window: HWND, release: Release) {
        with_app(|app| app.download = Download::Downloading(None));
        refresh();
        let target = window.0 as isize;
        std::thread::spawn(move || {
            let post = |message: u32, value: usize| unsafe {
                let _ = PostMessageW(Some(HWND(target as *mut _)), message, WPARAM(value), LPARAM(0));
            };
            let mut last = None;
            let path = update::download_installer(&release, |received, total| {
                let done = total.filter(|&t| t > 0).map(|t| (received.min(t) * 1000 / t) as usize);
                // Only when the bar moves a whole step.
                if done != last {
                    last = done;
                    post(WM_PROGRESS, done.unwrap_or(UNKNOWN));
                }
            });
            post(WM_DOWNLOADED, path.is_some() as usize);
        });
    }

    /// The download is done: run the installer, or say why not.
    fn downloaded(ok: bool) {
        let release = with_app(|app| app.release.clone()).flatten();
        match release {
            Some(release) if ok => run_installer(&release),
            _ => {
                with_app(|app| app.download = Download::Failed);
                refresh();
            }
        }
    }

    /// Runs the downloaded installer without its wizard pages (it asks for Windows' permission
    /// first) and closes the dialog. The installer closes the top bar, replaces the programs and
    /// starts the new top bar.
    fn run_installer(release: &Release) {
        let path = wide(&update::installer_path(release).to_string_lossy());
        let result = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(path.as_ptr()), w!("/SILENT"), PCWSTR::null(), SW_SHOWNORMAL) };
        // ShellExecute's success is any value above 32.
        if result.0 as isize > 32 {
            let mut state = update::State::load(&win::data_directory());
            state.mark_shown(update::now());
            state.save();
            if let Some(window) = with_app(|app| app.window) {
                unsafe {
                    let _ = DestroyWindow(window);
                }
            }
        } else {
            with_app(|app| app.download = Download::NotStarted);
            refresh();
        }
    }

    /// The update dialog's buttons don't answer for a moment after it opens.
    fn guarded() -> bool {
        with_app(|app| app.screen == Screen::Update && app.opened.elapsed() < GUARD).unwrap_or(false)
    }

    fn action_at(lparam: LPARAM) -> Option<Action> {
        let x = (lparam.0 & 0xFFFF) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
        action_at_point(x, y)
    }

    /// What is at a point in client pixels. The clickable parts are in content coordinates.
    fn action_at_point(x: f32, y: f32) -> Option<Action> {
        with_app(|app| {
            let (x, y) = (x * 96.0 / app.dpi, y * 96.0 / app.dpi + app.scroll);
            app.hits.iter().rev().find(|(rect, _)| rect.contains(x, y)).map(|(_, action)| *action)
        })
        .flatten()
    }

    fn set_hover(action: Option<Action>) {
        let changed = with_app(|app| std::mem::replace(&mut app.hover, action) != action).unwrap_or(false);
        if changed {
            if let Some(window) = with_app(|app| app.window) {
                unsafe {
                    let _ = InvalidateRect(Some(window), None, false);
                }
            }
        }
    }

    unsafe extern "system" fn window_procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match message {
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = unsafe { BeginPaint(window, &mut paint) };
                let mut client = RECT::default();
                unsafe {
                    let _ = GetClientRect(window, &mut client);
                }
                with_app(|app| {
                    let mut hits = Vec::new();
                    app.gfx.paint(dc, client.right, client.bottom, app.dpi, |canvas| {
                        let (w, h) = (client.right as f32 * 96.0 / app.dpi, client.bottom as f32 * 96.0 / app.dpi);
                        canvas.fill_rect(Rect::new(0.0, 0.0, w, h), BG);
                        let mut ctx = Ctx { canvas: Some(canvas), gfx: &app.gfx, hover: app.hover, hits: Vec::new(), dy: app.scroll };
                        match app.screen {
                            Screen::Settings => {
                                draw_settings(&mut ctx, &app.settings, app.check, app.shortcut_count, app.learned_count);
                            }
                            Screen::Shortcuts => {
                                if let Some(d) = app.dialog.as_ref() {
                                    shortcuts::draw(&mut ctx, d);
                                }
                            }
                            Screen::Learned => {
                                if let Some(state) = app.learned.as_ref() {
                                    learned::draw(&mut ctx, state);
                                }
                            }
                            Screen::About => {
                                draw_about(&mut ctx, app.check);
                            }
                            Screen::BijoyLayout => {
                                guide::draw_bijoy(&mut ctx);
                            }
                            Screen::PhoneticGuide => {
                                guide::draw_phonetic(&mut ctx);
                            }
                            Screen::Update => {
                                draw_update(&mut ctx, app.release.as_ref(), app.opened.elapsed() >= GUARD, app.download);
                            }
                            Screen::Uninstall => {
                                draw_uninstall(&mut ctx, app.wipe, app.uninstall_failed);
                            }
                        }
                        hits = ctx.hits;
                        // The scrollbar, over everything, when the content doesn't fit.
                        if let Some(bar) = thumb(app) {
                            let alpha = if app.drag.is_some() { 0.42 } else { 0.22 };
                            canvas.fill_round(bar, BAR_WIDTH / 2.0, Color(0xFFFFFF, alpha));
                        }
                    });
                    app.hits = hits;
                });
                unsafe {
                    let _ = EndPaint(window, &paint);
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEMOVE => {
                if drag_bar(lparam) {
                    return LRESULT(0);
                }
                set_hover(action_at(lparam));
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut track);
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                set_hover(None);
                LRESULT(0)
            }
            WM_SETCURSOR => {
                // A hand over what can be clicked.
                let over = with_app(|app| app.hover.is_some()).unwrap_or(false);
                if over && (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                    unsafe {
                        SetCursor(LoadCursorW(None, IDC_HAND).ok());
                    }
                    return LRESULT(1);
                }
                unsafe { DefWindowProcW(window, message, wparam, lparam) }
            }
            WM_LBUTTONDOWN => {
                press_bar(window, lparam);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let notches = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                scroll_by(-notches * WHEEL_STEP);
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                release_bar(window);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                // The end of a drag of the scrollbar isn't a click.
                if release_bar(window) {
                    return LRESULT(0);
                }
                if let Some(action) = action_at(lparam) {
                    if !guarded() {
                        act(action);
                    }
                }
                LRESULT(0)
            }
            WM_KEYDOWN if [VK_UP, VK_DOWN, VK_PRIOR, VK_NEXT, VK_HOME, VK_END].iter().any(|k| k.0 == wparam.0 as u16) => {
                let view = with_app(|app| app.view).unwrap_or(0.0);
                let key = wparam.0 as u16;
                match key {
                    k if k == VK_UP.0 => scroll_by(-WHEEL_STEP / 2.0),
                    k if k == VK_DOWN.0 => scroll_by(WHEEL_STEP / 2.0),
                    k if k == VK_PRIOR.0 => scroll_by(-view * 0.9),
                    k if k == VK_NEXT.0 => scroll_by(view * 0.9),
                    k if k == VK_HOME.0 => scroll_to(0.0),
                    _ => scroll_to(f32::MAX),
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
                // Esc closes the About box; in the update dialog it is "পরে".
                match with_app(|app| app.screen) {
                    Some(Screen::About | Screen::Shortcuts | Screen::Learned | Screen::BijoyLayout | Screen::PhoneticGuide | Screen::Uninstall) => unsafe {
                        let _ = DestroyWindow(window);
                    },
                    Some(Screen::Update) if !guarded() => update_choice(Action::Later),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                shortcuts::command(window, wparam);
                LRESULT(0)
            }
            WM_CTLCOLOREDIT => match shortcuts::colors(HDC(wparam.0 as *mut _)) {
                Some(brush) => brush,
                None => unsafe { DefWindowProcW(window, message, wparam, lparam) },
            },
            WM_CHECKED => {
                checked(Check::from_code(wparam.0));
                LRESULT(0)
            }
            WM_PROGRESS => {
                let done = (wparam.0 != UNKNOWN).then(|| wparam.0.min(1000) as u16);
                let changed = with_app(|app| {
                    let changed = matches!(app.download, Download::Downloading(_));
                    if changed {
                        app.download = Download::Downloading(done);
                    }
                    changed
                })
                .unwrap_or(false);
                if changed {
                    unsafe {
                        let _ = InvalidateRect(Some(window), None, false);
                    }
                }
                LRESULT(0)
            }
            WM_DOWNLOADED => {
                downloaded(wparam.0 == 1);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == GUARD_TIMER => {
                // The update dialog's buttons answer now.
                unsafe {
                    let _ = KillTimer(Some(window), GUARD_TIMER);
                    let _ = InvalidateRect(Some(window), None, false);
                }
                LRESULT(0)
            }
            WM_TIMER => {
                // The layout may have changed from the top bar meanwhile, and the shortcuts in
                // their dialog.
                let changed = with_app(|app| {
                    let count = app.shortcuts.all().len();
                    let shortcuts_changed = std::mem::replace(&mut app.shortcut_count, count) != count;
                    let learned = if app.screen == Screen::Settings { learned::learned_count() } else { app.learned_count };
                    let learned_changed = std::mem::replace(&mut app.learned_count, learned) != learned;
                    app.settings.reload_if_changed() || shortcuts_changed || learned_changed
                });
                // The dialog of what the keyboard learned: typing in an app meanwhile learns more.
                let learned_changed = learned::reload_if_changed();
                if changed.unwrap_or(false) || learned_changed {
                    refresh();
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
        }
    }
}
