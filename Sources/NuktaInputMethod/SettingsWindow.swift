import Cocoa
import NuktaPhonetic

/// সেটিংস, opened from the নু menu. Every change is saved and applied straight away.
///
/// The same design as on Windows (the settings preview): the layout switch in the head, beside the
/// name. With ফোনেটিক two columns: on the left আপডেট, সমস্যা বা মতামত and দরকারি শর্টকাট; on the
/// right how phonetic typing behaves (লেখার ধরন, শব্দের লিস্ট, লিস্ট দেখানো, শর্টকাট ও ডাটা). With
/// বিজয় only the left column's cards, across the whole width: Bijoy uses none of the rest.
/// Windows' সাধারণ সেটিংস card holds only its toggle sound, which the Mac doesn't have, so it is
/// left out here; the Mac's own keys are shown (⌃ Space, not F12).
final class SettingsWindow: NSObject, NSWindowDelegate {
    static let shared = SettingsWindow()

    private var window: NSWindow?
    /// What "এখনই দেখুন" last found, shown beside it.
    private var status: (text: String, color: NSColor)?
    private var checking = false

    private static let width: CGFloat = 860
    private static let pad: CGFloat = 24
    private static let gap: CGFloat = 16
    /// The window is at most this tall; the rest scrolls (Windows' `SETTINGS_MAX_HEIGHT`).
    private static let maxHeight: CGFloat = 640
    /// The layout switch and what is under it, at the head's right.
    private static let switchWidth: CGFloat = 360

    private static let modes: [(TypingMode, String, String)] = [
        (.phoneticFirst, "ফোনেটিক আগে", "যেমন লিখবেন, তেমন বসবে। যে শব্দ বাছবেন, পরের বার সেটা আগে আসবে।"),
        (.smart, "স্মার্ট", "ঠিক বানানের শব্দ নিজেই বসে: sonar → সোনার"),
        (.phoneticOnly, "শুধু ফোনেটিক", "শব্দের লিস্ট আসে না।"),
    ]

    /// The website's privacy policy: what ব্যবহারের ডাটা পাঠান sends.
    static let privacyURL = URL(string: "https://www.nuktasolutions.com/nukta-bangla-keyboard/privacy")!

    func show() {
        let first = window == nil
        if first {
            let window = DarkWindow(contentRect: NSRect(x: 0, y: 0, width: Self.width, height: 10),
                                    styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
            window.title = "নুকতা বাংলা — সেটিংস"
            Theme.style(window)
            window.delegate = self
            self.window = window
        }
        render()
        // An agent app has to bring itself forward, or the window opens behind the current app.
        NSApp.activate(ignoringOtherApps: true)
        if first { window?.center() }
        window?.makeKeyAndOrderFront(nil)
        window?.orderFrontRegardless()
    }

    // MARK: Building

    /// Builds the window's content from the saved settings; the window follows its height
    /// (বিজয় ⇄ ফোনেটিক), its top staying where it is.
    private func render() {
        guard let window else { return }
        let phonetic = Settings.layout == .phonetic
        let full = Self.width - 2 * Self.pad
        let column = (full - Self.gap) / 2
        let leftWidth = phonetic ? column : full

        var left: [NSView] = [updateCard(width: leftWidth), feedbackCard(width: leftWidth)]
        if phonetic { left.append(shortcutsCard(width: column)) }
        let leftColumn = Theme.vstack(left, spacing: Self.gap)
        var columns: NSView = leftColumn
        if phonetic {
            let right = Theme.vstack([typingCard(width: column), wordListCard(width: column),
                                      listLookCard(width: column), yourDataCard(width: column)], spacing: Self.gap)
            // Side by side, each column as tall as its own cards.
            let row = NSView()
            let fit = row.heightAnchor.constraint(equalToConstant: 0)
            fit.priority = .defaultLow
            for column in [leftColumn, right] {
                column.translatesAutoresizingMaskIntoConstraints = false
                row.addSubview(column)
                column.topAnchor.constraint(equalTo: row.topAnchor).isActive = true
                column.bottomAnchor.constraint(lessThanOrEqualTo: row.bottomAnchor).isActive = true
            }
            NSLayoutConstraint.activate([
                fit,
                leftColumn.leadingAnchor.constraint(equalTo: row.leadingAnchor),
                right.leadingAnchor.constraint(equalTo: leftColumn.trailingAnchor, constant: Self.gap),
                right.trailingAnchor.constraint(equalTo: row.trailingAnchor),
            ])
            columns = row
        }

        let foot = Theme.wrapping("বদলালে সাথে সাথে সব অ্যাপে কাজ করে", Fonts.ui(12), Theme.faint, width: full,
                                  alignment: .center)

        let stack = Theme.vstack([head(width: full), columns, foot, uninstallLink(width: full)], spacing: 14)
        stack.setCustomSpacing(20, after: stack.arrangedSubviews[0])
        stack.edgeInsets = NSEdgeInsets(top: 16, left: Self.pad, bottom: 18, right: Self.pad)

        // At most `maxHeight` tall (less on a short screen), as on Windows; the rest scrolls, and a
        // change keeps the place it was scrolled to.
        let content = Theme.content(stack, width: Self.width)
        let natural = content.fittingSize
        let screen = (window.screen ?? NSScreen.main)?.visibleFrame.height ?? 800
        let view = min(natural.height, Self.maxHeight, max(240, screen - 60))
        let previous = (window.contentView as? NSScrollView)?.contentView.bounds.origin.y ?? 0
        let scroll = NSScrollView()
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = natural.height > view
        scroll.scrollerStyle = .overlay
        scroll.documentView = FlippedView(content)

        let old = window.frame
        window.contentView = scroll
        let size = window.frameRect(forContentRect: NSRect(x: 0, y: 0, width: natural.width, height: view)).size
        window.setFrame(NSRect(x: old.minX, y: old.maxY - size.height, width: size.width, height: size.height),
                        display: true)
        scroll.contentView.scroll(to: NSPoint(x: 0, y: min(previous, max(0, natural.height - view))))
        scroll.reflectScrolledClipView(scroll.contentView)
    }

    /// The head: the logo, name and version on the left; the layout switch on the right, with the
    /// keys that switch Bangla on and off and the layout's guide under it.
    private func head(width: CGFloat) -> NSView {
        let titles = Theme.vstack([
            Theme.label("নুকতা বাংলা", Fonts.ui(21, weight: .bold), Theme.ink),
            Theme.label("সেটিংস · ভার্সন \(Updates.banglaDigits(Updates.current))", Fonts.ui(13), Theme.dim),
        ], spacing: 0)
        let brand = NSStackView(views: [Logo(width: 49), titles])
        brand.spacing = 14
        brand.alignment = .centerY

        // ফোনেটিক first, বিজয় second.
        let layouts: [Layout] = [.phonetic, .bijoy]
        let segments = Segmented(
            [.init(title: "ফোনেটিক", sub: "ami → আমি", symbol: "translate"),
             .init(title: "বিজয়", sub: "চেনা বিজয়", symbol: "keyboard")],
            selected: layouts.firstIndex(of: Settings.layout) ?? 0, height: 52
        ) { [weak self] index in
            self?.change { Settings.layout = layouts[index] }
        }
        segments.widthAnchor.constraint(equalToConstant: Self.switchWidth).isActive = true

        let onOff = NSStackView(views: [
            Theme.symbol("power", size: 11, color: .hex(0xFFFFFF, 0.5)),
            Theme.label("বাংলা চালু/বন্ধ:", Fonts.ui(12), Theme.dim),
            KeyCap("⌃ Space"),
        ])
        onOff.spacing = 6
        onOff.alignment = .centerY
        // How to type in the layout picked: its own window (GuideWindow).
        let bijoy = Settings.layout == .bijoy
        let guide = DialogButton(title: bijoy ? "কোন বোতামে কী" : "কীভাবে লিখবেন", brand: false,
                                 target: self, action: #selector(openGuide(_:)), small: true, symbol: "info.circle")
        let under = NSView()
        for view in [onOff, guide] as [NSView] {
            view.translatesAutoresizingMaskIntoConstraints = false
            under.addSubview(view)
            view.centerYAnchor.constraint(equalTo: under.centerYAnchor).isActive = true
        }
        NSLayoutConstraint.activate([
            onOff.leadingAnchor.constraint(equalTo: under.leadingAnchor, constant: 2),
            guide.trailingAnchor.constraint(equalTo: under.trailingAnchor),
            under.widthAnchor.constraint(equalToConstant: Self.switchWidth),
            under.heightAnchor.constraint(equalToConstant: 28),
        ])
        let layoutSwitch = Theme.vstack([segments, under], spacing: 8)

        let head = NSView()
        for view in [brand, layoutSwitch] as [NSView] {
            view.translatesAutoresizingMaskIntoConstraints = false
            head.addSubview(view)
        }
        NSLayoutConstraint.activate([
            head.widthAnchor.constraint(equalToConstant: width),
            brand.leadingAnchor.constraint(equalTo: head.leadingAnchor),
            brand.centerYAnchor.constraint(equalTo: segments.centerYAnchor),
            layoutSwitch.topAnchor.constraint(equalTo: head.topAnchor),
            layoutSwitch.trailingAnchor.constraint(equalTo: head.trailingAnchor),
            layoutSwitch.bottomAnchor.constraint(equalTo: head.bottomAnchor),
        ])
        return head
    }

    @objc private func openGuide(_ sender: Any?) {
        (Settings.layout == .bijoy ? GuideWindow.bijoy : GuideWindow.phonetic).show()
    }

    /// A card: `views` one under another, 10 points apart (12 after the heading, or as `spacing`
    /// says after a view), `width` wide.
    private static func card(_ views: [NSView], width: CGFloat, spacing: [(NSView, CGFloat)] = []) -> Card {
        let stack = Theme.vstack(views, spacing: 10)
        if let heading = views.first {
            stack.setCustomSpacing(12, after: heading)
        }
        for (view, space) in spacing {
            stack.setCustomSpacing(space, after: view)
        }
        return Card(stack, width: width)
    }

    /// `text` on the left and `button` on the right, `width` wide.
    private static func textAndButton(_ text: String, _ button: DialogButton, width: CGFloat) -> NSView {
        let buttonWidth = button.constraints.first { $0.firstAttribute == .width }?.constant ?? 100
        let label = Theme.wrapping(text, Fonts.ui(12.5), Theme.dim, width: width - buttonWidth - 16)
        let row = NSStackView(views: [label, button])
        row.spacing = 16
        row.alignment = .centerY
        return row
    }

    private func typingCard(width: CGFloat) -> NSView {
        let inner = width - 32
        let mode = Settings.typingMode
        let modes = Self.modes.enumerated().map { index, entry in
            ModeCard(title: entry.1, tag: index == 0 ? "পরামর্শ" : nil, detail: entry.2, on: mode == entry.0,
                     width: inner) { [weak self] in
                self?.change { Settings.typingMode = entry.0 }
            }
        }
        let bisarga = Settings.colonIsBisarga
        let colon = Segmented([.init(title: "কোলন  :"), .init(title: "বিসর্গ  দুঃ")], selected: bisarga ? 1 : 0,
                              height: 36) { [weak self] index in
            self?.change { Settings.colonIsBisarga = index == 1 }
        }
        colon.widthAnchor.constraint(equalToConstant: 190).isActive = true
        let colonRow = Theme.row(": চাপলে কী বসবে", detail: "দুঃখ-র মতো শব্দ লিস্টে সবসময় পাবেন।",
                                 accessory: colon, accessoryWidth: 190, width: inner)
        let list = Theme.vstack(modes, spacing: 8)
        let rule = Theme.rule(width: inner)
        return Self.card([Theme.heading("textformat", "লেখার ধরন"), list, rule, colonRow], width: width,
                         spacing: [(list, 12), (rule, 13)])
    }

    /// শব্দের লিস্ট: what the list offers.
    private func wordListCard(width: CGFloat) -> NSView {
        let inner = width - 32
        var views: [NSView] = [Theme.heading("list.bullet", "শব্দের লিস্ট")]
        let toggles: [(String, String, Bool, (Bool) -> Void)] = [
            ("অটোকারেক্ট", "ভুল বানান ঠিক করে দেখায়", Settings.autocorrect, { Settings.autocorrect = $0 }),
            ("ইমোজি", "হাসি → 😄", Settings.emoji, { Settings.emoji = $0 }),
            ("ইংরেজি শব্দ", "ইংরেজিটাও লিস্টে থাকে: ami", Settings.englishWord, { Settings.englishWord = $0 }),
        ]
        for (index, (title, detail, on, set)) in toggles.enumerated() {
            if index > 0 { views.append(Theme.rule(width: inner)) }
            let toggle = Switch(on: on) { [weak self] in self?.change { set(!on) } }
            views.append(Theme.row(title, detail: detail, accessory: toggle, accessoryWidth: 40, width: inner))
        }
        let card = Self.card(views, width: width)
        // Phonetic-only has no list: these don't apply to it.
        if Settings.typingMode == .phoneticOnly { card.disable() }
        return card
    }

    /// লিস্ট দেখানো: where the list opens and how it is laid out.
    private func listLookCard(width: CGFloat) -> NSView {
        let inner = width - 32
        var views: [NSView] = [Theme.heading("rectangle.split.2x2", "লিস্ট দেখানো")]
        let positions: [PopupPosition] = [.below, .above]
        let directions: [PopupDirection] = [.vertical, .horizontal]
        let position = Segmented([.init(title: "লেখার নিচে"), .init(title: "লেখার উপরে")],
                                 selected: positions.firstIndex(of: Settings.popupPosition) ?? 0, height: 36) { [weak self] index in
            self?.change { Settings.popupPosition = positions[index] }
        }
        let direction = Segmented([.init(title: "উপর-নিচে"), .init(title: "পাশাপাশি")],
                                  selected: directions.firstIndex(of: Settings.popupDirection) ?? 0, height: 36) { [weak self] index in
            self?.change { Settings.popupDirection = directions[index] }
        }
        for (index, (title, control)) in [("লিস্টের জায়গা", position), ("লিস্ট সাজানো", direction)].enumerated() {
            control.widthAnchor.constraint(equalToConstant: 190).isActive = true
            if index > 0 { views.append(Theme.rule(width: inner)) }
            views.append(Theme.row(title, accessory: control, accessoryWidth: 190, width: inner))
        }
        let card = Self.card(views, width: width)
        if Settings.typingMode == .phoneticOnly { card.disable() }
        return card
    }

    /// শর্টকাট ও ডাটা: the user's shortcuts and what the keyboard learned, each with its window.
    private func yourDataCard(width: CGFloat) -> NSView {
        let inner = width - 32
        let shortcuts = Shortcuts(directory: Settings.dataDirectory).all.count
        let shortcutCount = shortcuts == 0 ? "এখনো একটাও নেই।" : "\(Updates.banglaDigits(String(shortcuts)))টা আছে।"
        let learned = LearnedWindow.learnedCount()
        let learnedCount = learned == 0 ? "এখনো কিছু শেখেনি।" : "\(Updates.banglaDigits(String(learned)))টা শিখেছে।"

        func part(_ symbol: String, _ title: String, _ text: String, _ button: DialogButton) -> NSView {
            let titleRow = NSStackView(views: [Theme.symbol(symbol, size: 12, color: .hex(0xFFFFFF, 0.75)),
                                               Theme.label(title, Fonts.ui(14), Theme.ink)])
            titleRow.spacing = 6
            titleRow.alignment = .centerY
            return Theme.vstack([titleRow, Self.textAndButton(text, button, width: inner)], spacing: 4)
        }
        let card = Self.card([
            Theme.heading("book", "শর্টকাট ও ডাটা"),
            part("bolt", "আপনার শর্টকাট করা শব্দ",
                 "ছোট করে লিখলে পুরোটা আসে: asw → আসসালামু আলাইকুম। \(shortcutCount)",
                 DialogButton(title: "যোগ করুন…", brand: false, target: self, action: #selector(openShortcuts(_:)))),
            Theme.rule(width: inner),
            part("sparkles", "কিবোর্ড যা শিখেছে",
                 "নতুন শব্দ দুবার লিখলে মনে রাখে: raf → রাফসান। \(learnedCount)",
                 DialogButton(title: "দেখুন…", brand: false, target: self, action: #selector(openLearned(_:)))),
        ], width: width)
        // Shortcuts and new words come with the list: not in phonetic-only.
        if Settings.typingMode == .phoneticOnly { card.disable() }
        return card
    }

    @objc private func openShortcuts(_ sender: Any?) {
        ShortcutsWindow.shared.onChange = { [weak self] in self?.render() }
        ShortcutsWindow.shared.show()
    }

    @objc private func openLearned(_ sender: Any?) {
        LearnedWindow.shared.onChange = { [weak self] in self?.render() }
        LearnedWindow.shared.show()
    }

    /// দরকারি শর্টকাট: the keys, one list.
    private func shortcutsCard(width: CGFloat) -> NSView {
        let inner = width - 32
        let rows: [([String], String)] = [
            (["⌃", "+", "Space"], "বাংলা চালু বা বন্ধ"),
            (["Space"], "শব্দ বসে, সাথে স্পেস"),
            (["Return"], "শব্দ বসে, লাইন বদলায় না"),
            (["↑", "↓", "বা", "Tab"], "অন্য শব্দে যায়"),
            (["1", "থেকে", "9"], "ওই নম্বরের শব্দ বসে"),
            (["Esc"], "লেখাটা বাতিল"),
            (["⌥", "+", "⌫"], "পুরো শব্দ মোছে"),
        ]
        let keysWidth: CGFloat = 150
        var lines: [NSView] = []
        for (keys, meaning) in rows {
            // Keys right-aligned in their column, with "বা" / "থেকে" / "+" between them.
            let caps = NSStackView(views: keys.map { key -> NSView in
                ["বা", "থেকে", "+"].contains(key) ? Theme.label(key, Fonts.ui(11.5), Theme.dim) : KeyCap(key)
            })
            caps.spacing = 4
            caps.translatesAutoresizingMaskIntoConstraints = false
            let column = NSView()
            column.addSubview(caps)
            NSLayoutConstraint.activate([
                caps.trailingAnchor.constraint(equalTo: column.trailingAnchor),
                caps.topAnchor.constraint(equalTo: column.topAnchor),
                caps.bottomAnchor.constraint(equalTo: column.bottomAnchor),
                column.widthAnchor.constraint(equalToConstant: keysWidth),
            ])
            let line = NSStackView(views: [
                column,
                Theme.wrapping(meaning, Fonts.ui(13), .hex(0xFFFFFF, 0.78), width: inner - keysWidth - 14),
            ])
            line.spacing = 14
            line.alignment = .centerY
            lines.append(line)
        }
        return Self.card([Theme.heading("command", "দরকারি শর্টকাট"), Theme.vstack(lines, spacing: 9)], width: width)
    }

    private func updateCard(width: CGFloat) -> NSView {
        let inner = width - 32
        let auto = Settings.autoUpdateCheck
        let toggle = Switch(on: auto) { [weak self] in self?.change { Settings.autoUpdateCheck = !auto } }
        let button = DialogButton(title: "এখনই দেখুন", brand: false, target: self, action: #selector(checkNow(_:)))
        button.isEnabled = !checking
        let status = status ?? ("এখন ভার্সন \(Updates.banglaDigits(Updates.current))", Theme.dim)
        let buttonWidth = button.constraints.first { $0.firstAttribute == .width }?.constant ?? 100
        let label = Theme.wrapping(status.text, Fonts.ui(12.5), status.color, width: inner - buttonWidth - 16)
        let checkRow = NSStackView(views: [label, button])
        checkRow.spacing = 16
        checkRow.alignment = .centerY
        return Self.card([
            Theme.heading("arrow.triangle.2.circlepath", "আপডেট"),
            Theme.row("অটোমেটিক আপডেট", accessory: toggle, accessoryWidth: 40, width: inner),
            Theme.rule(width: inner),
            checkRow,
        ], width: width)
    }

    /// সমস্যা বা মতামত: মতামত দিন opens the website's feedback form. Under it, the switch for
    /// sending usage data, with a link to the privacy policy.
    private func feedbackCard(width: CGFloat) -> NSView {
        let inner = width - 32
        let feedback = Self.textAndButton(
            "সমস্যা বা পরামর্শ থাকলে আমাদের জানান।",
            DialogButton(title: "মতামত দিন", brand: false, target: self, action: #selector(openFeedback(_:))),
            width: inner)

        let send = Settings.sendUsageStats
        let toggle = Switch(on: send) { [weak self] in self?.change { Settings.sendUsageStats = !send } }
        let labelWidth = inner - 40 - 16
        let labels = Theme.vstack([
            Theme.label("কিবোর্ড উন্নত করতে সাহায্য করুন", Fonts.ui(14), Theme.ink),
            Theme.textWithLink("ক্র্যাশ রিপোর্ট, ব্যবহারের পরিসংখ্যান চালু থাকলে কিবোর্ডটিকে আরও উন্নত করা যায়।", link: "প্রাইভেসি পলিসি",
                               url: Self.privacyURL, width: labelWidth),
        ], spacing: 2)
        labels.widthAnchor.constraint(equalToConstant: labelWidth).isActive = true
        let stats = NSStackView(views: [labels, toggle])
        stats.alignment = .centerY
        stats.spacing = 16
        stats.widthAnchor.constraint(equalToConstant: inner).isActive = true

        return Self.card([Theme.heading("bubble.left", "সমস্যা বা মতামত"), feedback, Theme.rule(width: inner), stats],
                         width: width)
    }

    /// The feedback form, told this keyboard's version and system. Nothing else goes in the link
    /// (docs/usage-stats-plan.md, ঙ).
    static var feedbackURL: URL? {
        URL(string: "https://www.nuktasolutions.com/nukta-bangla-keyboard/feedback?v=\(Updates.current)&os=macos")
    }

    @objc private func openFeedback(_ sender: Any?) {
        if let url = Self.feedbackURL { NSWorkspace.shared.open(url) }
    }

    /// নুকতা বাংলা আনইন্সটল করুন: a small underlined link under everything, not a button, so it
    /// isn't clicked by mistake (Uninstall.swift asks first).
    private func uninstallLink(width: CGFloat) -> NSView {
        let link = NSButton(title: "", target: self, action: #selector(uninstall(_:)))
        link.isBordered = false
        link.focusRingType = .none
        link.attributedTitle = NSAttributedString(string: "নুকতা বাংলা আনইন্সটল করুন", attributes: [
            .font: Fonts.ui(12), .foregroundColor: Theme.dim,
            .underlineStyle: NSUnderlineStyle.single.rawValue, .underlineColor: NSColor.hex(0xFFFFFF, 0.25),
        ])
        let row = NSStackView(views: [link])
        row.alignment = .centerY
        row.widthAnchor.constraint(equalToConstant: width).isActive = true
        return row
    }

    @objc private func uninstall(_ sender: Any?) {
        Uninstall.ask()
    }

    // MARK: Changes

    /// Saves a change and shows it. Rebuilt after the click that made it has been handled: the
    /// control clicked is replaced.
    private func change(_ save: @escaping () -> Void) {
        save()
        DispatchQueue.main.async { [weak self] in self?.render() }
    }

    /// "এখনই দেখুন": asks GitHub now. A new version opens the update dialog, even one skipped
    /// before: the user asked.
    @objc private func checkNow(_ sender: Any?) {
        checking = true
        status = ("দেখা হচ্ছে…", Theme.dim)
        DispatchQueue.main.async { [weak self] in self?.render() }
        Updates.shared.checkNow { [weak self] result in
            guard let self else { return }
            self.checking = false
            switch result {
            case .found(let release):
                self.status = ("নতুন ভার্সন এসেছে।", Theme.orange)
                UpdateWindow.shared.show(release, activate: true)
            case .latest:
                self.status = ("এটাই নতুন ভার্সন।", Theme.ink)
            case .failed:
                self.status = ("দেখা গেল না। ইন্টারনেট চালু করে আবার চেষ্টা করুন।", Theme.dim)
            }
            self.render()
        }
    }

    func windowWillClose(_ notification: Notification) {
        // Opened again, it shows the version, not an old answer.
        status = nil
    }
}
