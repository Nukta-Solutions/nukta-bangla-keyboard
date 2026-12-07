import Cocoa
import NuktaPhonetic

/// আপনার শর্টকাট করা শব্দ: where the user's shortcuts are added, changed and removed, opened by যোগ করুন… in
/// the settings. The design is the dialog in windows/design/settings-preview.html, as on Windows.
///
/// The rules and the file live in riti-bridge (`Shortcuts`); this is only the window. The code box
/// takes English letters only (the system switches to an English keyboard while it has the focus).
/// The text box takes Bangla, or English letters, which are turned into Bangla as phonetic typing
/// would (`shuvo kamona` → শুভ কামনা), with a preview under it.
final class ShortcutsWindow: NSObject, NSWindowDelegate, NSTextFieldDelegate {
    static let shared = ShortcutsWindow()

    /// Called after every change: the settings show how many there are.
    var onChange: (() -> Void)?

    private var window: NSWindow?
    private lazy var store = Shortcuts(directory: Settings.dataDirectory)
    private let codeField = RomanTextField()
    private let textField = NSTextField()
    /// The code whose text is being changed (picked in the list, or typed).
    private var editing: String?
    /// A code the user was warned about: pressing the button again saves it.
    private var pending: String?
    private var warning: String?
    /// The code typed is longer than 12 letters: shown in red, and not saved.
    private var tooLong = false
    /// The box takes more than a code may have, so a long one shows the red error instead of the
    /// keys just stopping.
    private static let codeBoxLimit = 40
    /// Shown when a space, digit or sign typed in the code box is dropped. A code can't have a
    /// space: in phonetic typing Space ends the word, so `suvo kemo` would never be one code.
    private static let lettersOnly = "কোডে শুধু ইংরেজি অক্ষর দিন, স্পেস বা সংখ্যা না।"

    private static let width: CGFloat = 460
    private static let pad: CGFloat = 24
    private static let codeWidth: CGFloat = 96
    private static let rowHeight: CGFloat = 38

    func show() {
        let first = window == nil
        if first { build() }
        update()
        NSApp.activate(ignoringOtherApps: true)
        if first { window?.center() }
        window?.makeKeyAndOrderFront(nil)
        window?.orderFrontRegardless()
        if first { window?.makeFirstResponder(codeField) }
    }

    // MARK: Building

    /// What changes as the user types: the button, the preview, the warning, the list. The text
    /// boxes themselves stay where they are, so typing in them (Bangla being composed included) is
    /// never interrupted.
    private let buttonHolder = NSView()
    private var buttonWidth: NSLayoutConstraint?
    private var textBoxWidth: NSLayoutConstraint?
    private let preview = NSTextField(labelWithString: "")
    private lazy var warningLabel = Theme.wrapping("", Fonts.ui(12.5), .hex(0xF0A24E), width: Self.inner)
    /// A code over 12 letters: the box's border and a line along its bottom go red, with this under it.
    private static let errorRed = NSColor.hex(0xE5484D)
    private lazy var errorLabel = Theme.wrapping("কোড ১২ অক্ষরের মধ্যে রাখুন।", Fonts.ui(12.5), .hex(0xFF6B6B),
                                                 width: Self.inner)
    private var codeBox: NSView?
    private let errorLine = Fill(NSColor.hex(0xE5484D))
    private let listHolder = NSView()
    private var listConstraints: [NSLayoutConstraint] = []

    private static let inner = width - 2 * pad

    /// The window and everything in it that stays: done once.
    private func build() {
        let window = DarkWindow(contentRect: NSRect(x: 0, y: 0, width: Self.width, height: 10),
                                styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "নুকতা বাংলা — আপনার শর্টকাট করা শব্দ"
        Theme.style(window)
        window.delegate = self
        self.window = window
        setUpFields()

        let title = Theme.label("আপনার শর্টকাট করা শব্দ", Fonts.ui(19, weight: .bold), Theme.ink)
        let lead = Theme.wrapping("কোডটা পুরো লিখলে লেখাটা লিস্টে সবার আগে আসে।",
                                  Fonts.ui(12.5), Theme.dim, width: Self.inner)
        let textBox = Self.box(textField)
        textBoxWidth = textBox.widthAnchor.constraint(equalToConstant: 200)
        textBoxWidth?.isActive = true
        let codeBox = Self.box(codeField)
        codeBox.widthAnchor.constraint(equalToConstant: Self.codeWidth).isActive = true
        self.codeBox = codeBox
        errorLine.translatesAutoresizingMaskIntoConstraints = false
        codeBox.addSubview(errorLine)
        NSLayoutConstraint.activate([
            errorLine.leadingAnchor.constraint(equalTo: codeBox.leadingAnchor, constant: 1),
            errorLine.trailingAnchor.constraint(equalTo: codeBox.trailingAnchor, constant: -1),
            errorLine.bottomAnchor.constraint(equalTo: codeBox.bottomAnchor, constant: -1),
            errorLine.heightAnchor.constraint(equalToConstant: 2),
        ])
        buttonHolder.translatesAutoresizingMaskIntoConstraints = false
        buttonHolder.heightAnchor.constraint(equalToConstant: 34).isActive = true
        buttonWidth = buttonHolder.widthAnchor.constraint(equalToConstant: 100)
        buttonWidth?.isActive = true
        let row = NSStackView(views: [codeBox, textBox, buttonHolder])
        row.spacing = 8
        row.alignment = .centerY
        // What each box takes, under it. The same on Windows and Linux.
        let codeHint = Theme.wrapping("শুধু ইংরেজি অক্ষর", Fonts.ui(12), Theme.faint, width: Self.codeWidth)
        let textHint = Theme.wrapping("বাংলা লিখতে কিবোর্ড নুকতায় বদলাতে হতে পারে। ইংরেজিতে লিখলেও বাংলা হয়ে যাবে।",
                                      Fonts.ui(12), Theme.faint, width: Self.inner - Self.codeWidth - 8)
        let hints = NSStackView(views: [codeHint, textHint])
        hints.spacing = 8
        hints.alignment = .top
        listHolder.translatesAutoresizingMaskIntoConstraints = false
        let foot = Theme.wrapping("বদলালে সাথে সাথে সব অ্যাপে কাজ করে", Fonts.ui(12), Theme.faint, width: Self.inner,
                                  alignment: .center)

        let stack = Theme.vstack([title, lead, row, hints, errorLabel, preview, warningLabel, listHolder, foot], spacing: 14)
        stack.setCustomSpacing(4, after: title)
        stack.setCustomSpacing(6, after: row)
        stack.setCustomSpacing(6, after: hints)
        stack.setCustomSpacing(6, after: errorLabel)
        stack.edgeInsets = NSEdgeInsets(top: 16, left: Self.pad, bottom: 18, right: Self.pad)
        window.contentView = Theme.content(stack, width: Self.width)
    }

    /// Shows the state: the button's words, the preview, the warning and the list; the window
    /// follows the content's height, its top staying where it is.
    private func update() {
        guard let window else { return }
        let title = pending != nil ? "তবুও যোগ করুন" : editing != nil ? "বদলান" : "যোগ করুন"
        buttonHolder.subviews.forEach { $0.removeFromSuperview() }
        let button = DialogButton(title: title, brand: true, target: self, action: #selector(save(_:)))
        button.translatesAutoresizingMaskIntoConstraints = false
        buttonHolder.addSubview(button)
        let width = button.constraints.first { $0.firstAttribute == .width }?.constant ?? 100
        NSLayoutConstraint.activate([
            button.topAnchor.constraint(equalTo: buttonHolder.topAnchor),
            button.leadingAnchor.constraint(equalTo: buttonHolder.leadingAnchor),
        ])
        buttonWidth?.constant = width
        textBoxWidth?.constant = Self.inner - Self.codeWidth - width - 16

        updatePreview()
        errorLabel.isHidden = !tooLong
        errorLine.isHidden = !tooLong
        codeBox?.layer?.borderColor = (tooLong ? Self.errorRed : Theme.border).cgColor
        warningLabel.stringValue = warning ?? ""
        warningLabel.isHidden = warning == nil

        NSLayoutConstraint.deactivate(listConstraints)
        listHolder.subviews.forEach { $0.removeFromSuperview() }
        let list = list(width: Self.inner)
        list.translatesAutoresizingMaskIntoConstraints = false
        listHolder.addSubview(list)
        listConstraints = [
            list.topAnchor.constraint(equalTo: listHolder.topAnchor),
            list.leadingAnchor.constraint(equalTo: listHolder.leadingAnchor),
            list.trailingAnchor.constraint(equalTo: listHolder.trailingAnchor),
            list.bottomAnchor.constraint(equalTo: listHolder.bottomAnchor),
        ]
        NSLayoutConstraint.activate(listConstraints)
        fit(window)
    }

    /// What the text will be, when it was typed in English letters.
    private func updatePreview() {
        let typed = textField.stringValue
        guard typed.contains(where: { $0.isASCII && $0.isLetter }) else {
            preview.isHidden = true
            return
        }
        let text = NSMutableAttributedString(string: "বসবে: ", attributes: [.font: Fonts.ui(12.5), .foregroundColor: Theme.dim])
        text.append(NSAttributedString(string: Shortcuts.transliterated(typed),
                                       attributes: [.font: Fonts.ui(13), .foregroundColor: Theme.ink]))
        preview.attributedStringValue = text
        preview.isHidden = false
    }

    private func fit(_ window: NSWindow) {
        guard let content = window.contentView else { return }
        content.layoutSubtreeIfNeeded()
        let old = window.frame
        let size = window.frameRect(forContentRect: NSRect(origin: .zero, size: content.fittingSize)).size
        window.setFrame(NSRect(x: old.minX, y: old.maxY - size.height, width: size.width, height: size.height),
                        display: true)
    }

    private func setUpFields() {
        for (field, placeholder, font) in [
            (codeField as NSTextField, "কোড: asw", NSFont.monospacedSystemFont(ofSize: 13.5, weight: .regular)),
            (textField, "পুরো লেখা", Fonts.ui(14)),
        ] {
            field.isBordered = false
            field.drawsBackground = false
            field.focusRingType = .none
            field.font = font
            field.textColor = Theme.ink
            field.usesSingleLineMode = true
            field.lineBreakMode = .byTruncatingTail
            field.placeholderAttributedString = NSAttributedString(
                string: placeholder, attributes: [.foregroundColor: Theme.faint, .font: Fonts.ui(13)])
            field.delegate = self
            field.target = self
            field.action = #selector(save(_:))
        }
    }

    /// A text field in a dark box with a border, 36 points high.
    private static func box(_ field: NSTextField) -> NSView {
        let box = Fill(Theme.box, radius: 6, border: Theme.border)
        field.translatesAutoresizingMaskIntoConstraints = false
        box.addSubview(field)
        NSLayoutConstraint.activate([
            box.heightAnchor.constraint(equalToConstant: 36),
            field.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 9),
            field.trailingAnchor.constraint(equalTo: box.trailingAnchor, constant: -9),
            field.centerYAnchor.constraint(equalTo: box.centerYAnchor),
        ])
        return box
    }

    /// Every shortcut in a card, or a line saying there are none. Over six, the list scrolls.
    private func list(width: CGFloat) -> NSView {
        let entries = store.all
        guard !entries.isEmpty else {
            let empty = Theme.wrapping("এখনো একটাও নেই।\nযেমন: asw → আসসালামু আলাইকুম", Fonts.ui(13), Theme.dim,
                                       width: width - 28, alignment: .center)
            return Card(empty, width: width, padding: NSEdgeInsets(top: 18, left: 14, bottom: 18, right: 14))
        }
        let rows = entries.map { entry in
            ShortcutRow(code: entry.code, text: entry.text, editing: entry.code == editing, width: width - 2,
                        height: Self.rowHeight,
                        onEdit: { [weak self] in self?.edit(entry.code, entry.text) },
                        onRemove: { [weak self] in self?.remove(entry.code) })
        }
        let stack = Theme.vstack(rows, spacing: 0)
        let height = CGFloat(min(entries.count, 6)) * Self.rowHeight
        let scroll = NSScrollView()
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = entries.count > 6
        scroll.scrollerStyle = .overlay
        scroll.documentView = FlippedView(stack)
        scroll.translatesAutoresizingMaskIntoConstraints = false
        scroll.widthAnchor.constraint(equalToConstant: width - 2).isActive = true
        scroll.heightAnchor.constraint(equalToConstant: height).isActive = true
        return Card(scroll, width: width, padding: NSEdgeInsets(top: 1, left: 1, bottom: 1, right: 1))
    }

    // MARK: Changes

    func controlTextDidChange(_ notification: Notification) {
        guard let field = notification.object as? NSTextField else { return }
        let hadWarning = warning != nil || pending != nil
        pending = nil
        warning = nil
        if field === codeField {
            // Only English letters stay (pasted text too). Nothing is composed in this box, so the
            // whole state can be shown again.
            let typed = codeField.stringValue
            let letters = { (text: Substring) in text.filter { $0.isASCII && $0.isLetter }.lowercased() }
            let kept = String(letters(typed[...]).prefix(Self.codeBoxLimit))
            if kept != typed {
                // The caret stays where the dropped key was typed (a space mid-code used to leave it
                // one letter further on).
                let caret = codeField.currentEditor()?.selectedRange.location ?? typed.utf16.count
                let before = typed.utf16.count >= caret ? typed[..<String.Index(utf16Offset: caret, in: typed)] : typed[...]
                codeField.stringValue = kept
                let location = min(letters(before).utf16.count, kept.utf16.count)
                codeField.currentEditor()?.selectedRange = NSRange(location: location, length: 0)
                // A space, digit or sign was dropped (not just a capital lowered): say why. The
                // next key takes the message away.
                if letters(typed[...]).count != typed.count { warning = Self.lettersOnly }
            }
            tooLong = kept.count > Shortcuts.maxCode
            editing = store.all.contains { $0.code == kept } ? kept : nil
            update()
        } else if hadWarning {
            update()
        } else {
            // The text box: only the preview, so a word being composed in it is left alone.
            updatePreview()
            if let window { fit(window) }
        }
    }

    /// যোগ করুন / বদলান / তবুও যোগ করুন, or Return in a box.
    @objc private func save(_ sender: Any?) {
        let code = codeField.stringValue.trimmingCharacters(in: .whitespaces).lowercased()
        let typed = textField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        // Too long: the red error under the box already says so.
        if code.count > Shortcuts.maxCode {
            window?.makeFirstResponder(codeField)
            return
        }
        guard code.count >= 2, code.allSatisfy({ $0.isASCII && $0.isLetter }) else {
            return warn("কোডে অন্তত ২টা ইংরেজি অক্ষর দিন।")
        }
        guard !typed.isEmpty else { return warn("পুরো লেখাটা দিন।") }
        let text = typed.contains(where: { $0.isASCII && $0.isLetter }) ? Shortcuts.transliterated(typed) : typed
        let exists = store.all.contains { $0.code == code }
        if !exists, pending != code, let word = Shortcuts.dictionaryWord(for: code) {
            return warn("\(code) লিখলে «\(word)» আসে। শর্টকাট করলে \(word)-এর আগে শর্টকাট আসবে। তবুও রাখতে আবার চাপুন।",
                        pending: code)
        }
        switch store.set(code: code, text: text) {
        case .success:
            clear()
        case .failure(.textTooLong):
            warn("লেখাটা ৩০০ অক্ষরের বেশি হতে পারবে না।")
        case .failure:
            warn("সেভ করা গেল না। আবার চেষ্টা করুন।")
        }
    }

    private func warn(_ text: String, pending: String? = nil) {
        warning = text
        self.pending = pending
        update()
    }

    private func edit(_ code: String, _ text: String) {
        editing = code
        pending = nil
        warning = nil
        tooLong = false
        codeField.stringValue = code
        textField.stringValue = text
        update()
        window?.makeFirstResponder(textField)
    }

    private func remove(_ code: String) {
        store.remove(code: code)
        if editing == code {
            clear()
        } else {
            changed()
        }
    }

    /// After a save: empty boxes, the caret in the code box.
    private func clear() {
        editing = nil
        pending = nil
        warning = nil
        tooLong = false
        codeField.stringValue = ""
        textField.stringValue = ""
        changed()
        window?.makeFirstResponder(codeField)
    }

    private func changed() {
        update()
        onChange?()
    }
}

/// A text field that takes English letters only: while it has the focus, the system switches to
/// an English keyboard, so `asw` stays `asw` even with নুকতা বাংলা selected.
final class RomanTextField: NSTextField {
    override func becomeFirstResponder() -> Bool {
        let became = super.becomeFirstResponder()
        if became, let editor = currentEditor() as? NSTextView {
            editor.inputContext?.allowedInputSourceLocales = [NSAllRomanInputSourcesLocaleIdentifier]
        }
        return became
    }
}

/// One shortcut in the list: its code, its text, and ✕. A click on the row picks it for changing.
private final class ShortcutRow: HoverView {
    private let code: String
    private let text: String
    private let editing: Bool
    private let onEdit: () -> Void
    private let onRemove: () -> Void

    init(code: String, text: String, editing: Bool, width: CGFloat, height: CGFloat,
         onEdit: @escaping () -> Void, onRemove: @escaping () -> Void) {
        self.code = code
        self.text = text
        self.editing = editing
        self.onEdit = onEdit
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
        let point = convert(event.locationInWindow, from: nil)
        if removeRect.contains(point) { onRemove() } else { onEdit() }
    }

    override func draw(_ dirtyRect: NSRect) {
        let hovered = pointer != nil
        if editing || hovered {
            (editing ? Theme.modeOn : Theme.box).setFill()
            NSBezierPath(roundedRect: bounds.insetBy(dx: 1, dy: 1), xRadius: 8, yRadius: 8).fill()
        }
        // The rule above every row but the first is the card's own top edge for the first.
        Theme.border.setFill()
        NSRect(x: 0, y: bounds.maxY - 1, width: bounds.width, height: 1).fill()

        let codeAttributes: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedSystemFont(ofSize: 13, weight: .regular), .foregroundColor: Theme.orange,
        ]
        let codeSize = (code as NSString).size(withAttributes: codeAttributes)
        (code as NSString).draw(at: NSPoint(x: 12, y: bounds.midY - codeSize.height / 2), withAttributes: codeAttributes)

        let style = NSMutableParagraphStyle()
        style.lineBreakMode = .byTruncatingTail
        let textAttributes: [NSAttributedString.Key: Any] = [
            .font: Fonts.ui(14), .foregroundColor: Theme.ink, .paragraphStyle: style,
        ]
        let left: CGFloat = 12 + 96 + 8
        let textHeight = (text as NSString).size(withAttributes: textAttributes).height
        (text as NSString).draw(in: NSRect(x: left, y: bounds.midY - textHeight / 2,
                                           width: removeRect.minX - 8 - left, height: textHeight),
                                withAttributes: textAttributes)

        let overRemove = pointer.map { removeRect.contains($0) } ?? false
        if overRemove {
            Theme.boxHover.setFill()
            NSBezierPath(roundedRect: removeRect, xRadius: 6, yRadius: 6).fill()
        }
        HoverView.draw("✕", font: Fonts.ui(12), color: overRemove ? Theme.ink : Theme.dim,
                       centredAt: NSPoint(x: removeRect.midX, y: removeRect.midY))
    }
}

/// A scroll view's document: its content from the top down (also the settings window's).
final class FlippedView: NSView {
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
