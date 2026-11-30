import Cocoa
import NuktaPhonetic
import UniformTypeIdentifiers

/// কিবোর্ড যা শিখেছে: what the keyboard has learned, opened by দেখুন… in the settings. The user can
/// forget a word or everything, and export or import it all. The same dialog as on Windows
/// (`windows/src/bin/settings/learned.rs`; design: the second dialog in windows/design/settings-preview.html).
///
/// The rules and the files live in riti-bridge (`Learning`); this is only the window. Everything
/// stays on this Mac; the export file goes only where the user saves it.
final class LearnedWindow: NSObject, NSWindowDelegate {
    static let shared = LearnedWindow()

    /// Called after every change: the settings show how many words have been learned.
    var onChange: (() -> Void)?

    private var window: NSWindow?
    private var words: [Learning.Word] = []
    private var summary = Learning.Summary()
    /// What the last button did, or what it asks.
    private var message: String?
    /// সব ভুলে যাও was pressed once: pressing it again forgets.
    private var confirmForget = false
    /// After an import: shortcuts whose code is here and in the file with different texts.
    private var conflicts: [(code: String, here: String, file: String)] = []
    /// Typing in an app meanwhile learns more: checked every second while the window is open.
    private var watch: Timer?

    private static let width: CGFloat = 480
    private static let pad: CGFloat = 24
    private static let inner = width - 2 * pad
    private static let rowHeight: CGFloat = 36
    private static let warn = NSColor.hex(0xF0A24E)
    /// The export file's suggested name.
    private static let fileName = "nukta-bangla-backup.json"

    private var directory: URL { Settings.dataDirectory }

    /// How many new words have been learned, for the settings card.
    static func learnedCount() -> Int {
        Learning(directory: Settings.dataDirectory).words.filter(\.learned).count
    }

    func show() {
        let first = window == nil
        if first {
            let window = DarkWindow(contentRect: NSRect(x: 0, y: 0, width: Self.width, height: 10),
                                    styleMask: [.titled, .closable], backing: .buffered, defer: false)
            window.title = "নুকতা বাংলা — কিবোর্ড যা শিখেছে"
            Theme.style(window)
            window.delegate = self
            self.window = window
        }
        message = nil
        confirmForget = false
        conflicts = []
        reload()
        render()
        NSApp.activate(ignoringOtherApps: true)
        if first { window?.center() }
        window?.makeKeyAndOrderFront(nil)
        window?.orderFrontRegardless()
        watch?.invalidate()
        watch = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in self?.reloadIfChanged() }
    }

    func windowWillClose(_ notification: Notification) {
        watch?.invalidate()
        watch = nil
    }

    private func reload() {
        words = Learning(directory: directory).words
        summary = Learning.summary(directory: directory)
    }

    private func reloadIfChanged() {
        let (oldWords, oldSummary) = (words, summary)
        reload()
        if oldWords != words || oldSummary != summary {
            render()
            onChange?()
        }
    }

    private static func bangla(_ n: Int) -> String { Updates.banglaDigits(String(n)) }

    // MARK: Building

    /// Builds the content from the state; the window follows its height, its top staying where it is.
    private func render() {
        guard let window else { return }
        let title = Theme.label("কিবোর্ড যা শিখেছে", Fonts.ui(19, weight: .bold), Theme.ink)
        let lead = Theme.wrapping("সব কিছু এই কম্পিউটারেই থাকে, বাইরে কিছু যায় না। এক্সপোর্টের ফাইল দিয়ে অন্য কম্পিউটারে বা মোবাইলে সব নিয়ে যাওয়া যায়।",
                                  Fonts.ui(12.5), Theme.dim, width: Self.inner)
        var views: [NSView] = [title, lead, chips(), Theme.caption("নতুন শব্দ"), list()]
        views.append(Theme.wrapping("লেখার সময় সাজেশন তালিকায় শব্দটা বাছাই করে ⇧⌦ (ল্যাপটপে fn ⇧ ⌫) চাপলেও কিবোর্ড সেটা ভুলে যায়।",
                                    Fonts.ui(12.5), Theme.dim, width: Self.inner))
        if let message {
            views.append(Theme.wrapping(message, Fonts.ui(12.5), Self.warn, width: Self.inner))
            if !conflicts.isEmpty {
                let keep = DialogButton(title: "এখানেরগুলো রাখুন", brand: false, target: self, action: #selector(keepMine(_:)))
                let take = DialogButton(title: "ফাইলেরগুলো নিন", brand: false, target: self, action: #selector(takeFile(_:)))
                let row = NSStackView(views: [keep, take])
                row.spacing = 8
                views.append(row)
            }
        }
        views.append(actions())
        views.append(Theme.wrapping("শর্টকাট এখানে মোছে না, সেগুলো \"নিজের শর্টকাট\" থেকে মুছতে হয়।", Fonts.ui(12), Theme.faint,
                                    width: Self.inner, alignment: .center))

        let stack = Theme.vstack(views, spacing: 12)
        stack.setCustomSpacing(4, after: title)
        stack.setCustomSpacing(14, after: lead)
        stack.setCustomSpacing(8, after: views[3])
        stack.edgeInsets = NSEdgeInsets(top: 16, left: Self.pad, bottom: 18, right: Self.pad)
        let content = Theme.content(stack, width: Self.width)
        window.contentView = content
        content.layoutSubtreeIfNeeded()
        let old = window.frame
        let size = window.frameRect(forContentRect: NSRect(origin: .zero, size: content.fittingSize)).size
        let top = old.height > 20 ? old.maxY : old.minY + size.height
        window.setFrame(NSRect(x: old.minX, y: top - size.height, width: size.width, height: size.height), display: true)
    }

    /// The counts, as chips in rows that wrap.
    private func chips() -> NSView {
        let counts: [(Int, String)] = [
            (summary.learned, "নতুন শব্দ"), (summary.learning, "শিখছে"),
            (summary.picks, "বাছাই মনে রাখা"), (summary.shortcuts, "শর্টকাট"),
        ]
        var rows: [[NSView]] = [[]]
        var used: CGFloat = 0
        for (n, text) in counts {
            let chip = Self.chip(Self.bangla(n), text)
            let width = chip.fittingSize.width
            if used > 0, used + width > Self.inner {
                rows.append([])
                used = 0
            }
            rows[rows.count - 1].append(chip)
            used += width + 8
        }
        return Theme.vstack(rows.map { row -> NSView in
            let line = NSStackView(views: row)
            line.spacing = 8
            return line
        }, spacing: 8)
    }

    private static func chip(_ number: String, _ text: String) -> NSView {
        let chip = Fill(Theme.box, radius: 8, border: Theme.border)
        let line = NSStackView(views: [Theme.label(number, Fonts.ui(16, weight: .semibold), Theme.ink),
                                       Theme.label(text, Fonts.ui(12.5), Theme.dim)])
        line.spacing = 5
        line.alignment = .firstBaseline
        line.translatesAutoresizingMaskIntoConstraints = false
        chip.addSubview(line)
        NSLayoutConstraint.activate([
            chip.heightAnchor.constraint(equalToConstant: 34),
            line.leadingAnchor.constraint(equalTo: chip.leadingAnchor, constant: 12),
            line.trailingAnchor.constraint(equalTo: chip.trailingAnchor, constant: -12),
            line.centerYAnchor.constraint(equalTo: chip.centerYAnchor),
        ])
        return chip
    }

    /// Every new word in a card, or a line saying there are none. Over six, the list scrolls.
    private func list() -> NSView {
        guard !words.isEmpty else {
            let empty = Theme.wrapping("এখনো কোনো নতুন শব্দ শেখেনি।\nঅভিধানে নেই এমন একটা শব্দ (যেমন একটা নাম) দুবার লিখে দেখুন।",
                                       Fonts.ui(13), Theme.dim, width: Self.inner - 28, alignment: .center)
            return Card(empty, width: Self.inner, padding: NSEdgeInsets(top: 18, left: 14, bottom: 18, right: 14))
        }
        let rows = words.map { word in
            WordRow(word: word.word, roman: word.roman,
                    count: word.learned ? "\(Self.bangla(word.count)) বার" : "আরও ১ বার", waiting: !word.learned,
                    width: Self.inner - 2, height: Self.rowHeight,
                    onRemove: { [weak self] in self?.forget(word.word) })
        }
        let stack = Theme.vstack(rows, spacing: 0)
        let scroll = NSScrollView()
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = words.count > 6
        scroll.scrollerStyle = .overlay
        scroll.documentView = TopDownView(stack)
        scroll.translatesAutoresizingMaskIntoConstraints = false
        scroll.widthAnchor.constraint(equalToConstant: Self.inner - 2).isActive = true
        scroll.heightAnchor.constraint(equalToConstant: CGFloat(min(words.count, 6)) * Self.rowHeight).isActive = true
        return Card(scroll, width: Self.inner, padding: NSEdgeInsets(top: 1, left: 1, bottom: 1, right: 1))
    }

    /// এক্সপোর্ট…, ইমপোর্ট… on the left; সব ভুলে যাও on the right.
    private func actions() -> NSView {
        let export = DialogButton(title: "এক্সপোর্ট…", brand: false, target: self, action: #selector(exportFile(_:)))
        let `import` = DialogButton(title: "ইমপোর্ট…", brand: false, target: self, action: #selector(importFile(_:)))
        let forget = DialogButton(title: confirmForget ? "নিশ্চিত? আবার চাপুন" : "সব ভুলে যাও", brand: false,
                                  target: self, action: #selector(forgetAll(_:)))
        let spacer = NSView()
        spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)
        let row = NSStackView(views: [export, `import`, spacer, forget])
        row.spacing = 8
        row.widthAnchor.constraint(equalToConstant: Self.inner).isActive = true
        return row
    }

    // MARK: Changes

    private func changed() {
        reload()
        render()
        onChange?()
    }

    /// The ✕ on a row.
    private func forget(_ word: String) {
        Learning(directory: directory).forget(word)
        message = "«\(word)» ভুলে গেছে, আর সাজেশনে আসবে না।"
        confirmForget = false
        changed()
    }

    /// সব ভুলে যাও: asks once, then forgets everything but the shortcuts.
    @objc private func forgetAll(_ sender: Any?) {
        conflicts = []
        if !confirmForget {
            confirmForget = true
            message = "নতুন শব্দ আর মনে রাখা বাছাই সব মুছে যাবে। শর্টকাট থাকবে।"
            return render()
        }
        confirmForget = false
        message = Learning.clear(directory: directory) ? "সব ভুলে গেছে। শর্টকাটগুলো আছে।" : "সব মোছা গেল না। আবার চেষ্টা করুন।"
        changed()
    }

    /// এক্সপোর্ট…: everything in one file, where the user chooses.
    @objc private func exportFile(_ sender: Any?) {
        guard let window else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = Self.fileName
        panel.allowedContentTypes = [.json]
        panel.beginSheetModal(for: window) { [weak self] response in
            guard let self, response == .OK, let url = panel.url else { return }
            self.confirmForget = false
            self.conflicts = []
            do {
                try Learning.export(directory: self.directory).write(to: url, atomically: true, encoding: .utf8)
                self.message = "\(url.lastPathComponent) সেভ হয়েছে। এটা দিয়ে অন্য কম্পিউটারে ইমপোর্ট করা যাবে।"
            } catch {
                self.message = "ফাইলটা সেভ করা গেল না।"
            }
            self.render()
        }
    }

    /// ইমপোর্ট…: merges an export file with what is here.
    @objc private func importFile(_ sender: Any?) {
        guard let window else { return }
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        panel.allowsMultipleSelection = false
        panel.beginSheetModal(for: window) { [weak self] response in
            guard let self, response == .OK, let url = panel.url else { return }
            self.confirmForget = false
            self.conflicts = []
            guard let text = try? String(contentsOf: url, encoding: .utf8) else {
                self.message = "ফাইলটা পড়া গেল না।"
                return self.render()
            }
            guard let report = Learning.importFile(text, directory: self.directory) else {
                self.message = "এটা নুকতা বাংলার এক্সপোর্ট ফাইল নয়।"
                return self.render()
            }
            var message = "ইমপোর্ট হয়েছে, আগের শেখার সঙ্গে মিলে গেছে: \(Self.bangla(report.words))টা শব্দ, "
                + "\(Self.bangla(report.picks))টা বাছাই, \(Self.bangla(report.shortcuts))টা নতুন শর্টকাট।"
            if !report.conflicts.isEmpty {
                let list = report.conflicts.map { "\($0.code) (এখানে «\($0.here)», ফাইলে «\($0.file)»)" }
                message += "\n\(Self.bangla(report.conflicts.count))টা শর্টকাটের কোড দুই জায়গাতেই আছে, লেখা আলাদা: "
                    + "\(list.joined(separator: ", "))। কোনগুলো রাখবেন?"
            }
            self.message = message
            self.conflicts = report.conflicts
            self.changed()
        }
    }

    /// The answer to an import's question.
    @objc private func keepMine(_ sender: Any?) {
        conflicts = []
        message = "এখানের শর্টকাটগুলো রাখা হয়েছে।"
        changed()
    }

    @objc private func takeFile(_ sender: Any?) {
        let shortcuts = Shortcuts(directory: directory)
        for conflict in conflicts {
            _ = shortcuts.set(code: conflict.code, text: conflict.file)
        }
        conflicts = []
        message = "ফাইলের শর্টকাটগুলো নেওয়া হয়েছে।"
        changed()
    }
}

/// One new word in the list: the word, how it was typed, how often, and ✕.
private final class WordRow: HoverView {
    private let word: String
    private let roman: String
    private let count: String
    private let waiting: Bool
    private let onRemove: () -> Void

    init(word: String, roman: String, count: String, waiting: Bool, width: CGFloat, height: CGFloat,
         onRemove: @escaping () -> Void) {
        self.word = word
        self.roman = roman
        self.count = count
        self.waiting = waiting
        self.onRemove = onRemove
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        widthAnchor.constraint(equalToConstant: width).isActive = true
        heightAnchor.constraint(equalToConstant: height).isActive = true
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    private var removeRect: NSRect {
        NSRect(x: bounds.maxX - 6 - 26, y: bounds.midY - 13, width: 26, height: 26)
    }

    override func mouseDown(with event: NSEvent) {
        if removeRect.contains(convert(event.locationInWindow, from: nil)) { onRemove() }
    }

    override func draw(_ dirtyRect: NSRect) {
        let overRemove = pointer.map { removeRect.contains($0) } ?? false
        if overRemove {
            Theme.box.setFill()
            NSBezierPath(roundedRect: bounds.insetBy(dx: 1, dy: 1), xRadius: 9, yRadius: 9).fill()
        }
        Theme.border.setFill()
        NSRect(x: 0, y: bounds.maxY - 1, width: bounds.width, height: 1).fill()

        let countWidth: CGFloat = 74, romanWidth: CGFloat = 110
        let countLeft = removeRect.minX - 8 - countWidth
        let romanLeft = countLeft - 8 - romanWidth
        let truncating = NSMutableParagraphStyle()
        truncating.lineBreakMode = .byTruncatingTail
        let right = NSMutableParagraphStyle()
        right.alignment = .right
        let columns: [(String, NSFont, NSColor, CGFloat, CGFloat, NSParagraphStyle)] = [
            (word, Fonts.ui(14), Theme.ink, CGFloat(12), romanLeft - 20, truncating),
            (roman, Fonts.ui(12.5), Theme.dim, romanLeft, romanWidth, truncating),
            (count, Fonts.ui(12), waiting ? Theme.orange : Theme.dim, countLeft, countWidth, right),
        ]
        for (text, font, color, left, width, style) in columns {
            let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color, .paragraphStyle: style]
            let height = (text as NSString).size(withAttributes: attributes).height
            (text as NSString).draw(in: NSRect(x: left, y: bounds.midY - height / 2, width: width, height: height),
                                    withAttributes: attributes)
        }
        HoverView.draw("✕", font: Fonts.ui(12), color: overRemove ? Theme.ink : Theme.dim,
                       centredAt: NSPoint(x: removeRect.midX, y: removeRect.midY))
    }
}

/// A scroll view's document: its content from the top down.
private final class TopDownView: NSView {
    init(_ content: NSView) {
        super.init(frame: .zero)
        content.translatesAutoresizingMaskIntoConstraints = false
        addSubview(content)
        NSLayoutConstraint.activate([
            content.topAnchor.constraint(equalTo: topAnchor),
            content.leadingAnchor.constraint(equalTo: leadingAnchor),
            content.trailingAnchor.constraint(equalTo: trailingAnchor),
            content.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        frame.size = content.fittingSize
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override var isFlipped: Bool { true }
}
