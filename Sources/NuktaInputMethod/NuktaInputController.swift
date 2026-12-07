import Cocoa
import InputMethodKit
import NuktaEngine
import NuktaPhonetic
import NuktaUsage

@objc(NuktaInputController)
final class NuktaInputController: IMKInputController {
    /// Bijoy: this controller's syllable engine and its writer (direct or marked text).
    private let engine = Engine()
    private var writer = ClientWriter()

    /// The layout this controller is typing with; follows `Settings.layout`.
    private var layout = Settings.layout
    /// Phonetic: marked text is on screen in this controller's client.
    private var hasMarked = false
    /// Last client seen, for committing outside a key event (a click in the list, a takeover).
    private weak var lastClient: Client?

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        layout = Settings.layout
        engine.reset()
        hasMarked = false
        if let client = sender as? Client {
            writer.configure(for: client)
            lastClient = client
        }
        if layout == .phonetic {
            // Nothing can be in flight for a client that is only now becoming active.
            Phonetic.shared.claim(self)
            Phonetic.shared.composer.discard()
            // The settings may have forgotten everything learned, or imported a file.
            Phonetic.shared.composer.reloadIfLearnedElsewhere()
            Phonetic.shared.panel.hide()
        }
        // At most once a day; the dialog it may open doesn't take the keyboard.
        Updates.shared.checkIfDue()
    }

    override func deactivateServer(_ sender: Any!) {
        commitAll(sender as? Client)
        UsageStats.shared.flush()
        super.deactivateServer(sender)
    }

    override func commitComposition(_ sender: Any!) {
        commitAll(sender as? Client)
    }

    // MARK: Input menu (the নু icon)

    override func menu() -> NSMenu! {
        let menu = NSMenu()
        for (title, layout, action) in [
            ("বিজয় লেআউট", Layout.bijoy, #selector(selectBijoy(_:))),
            ("ফোনেটিক", Layout.phonetic, #selector(selectPhonetic(_:))),
        ] {
            let item = NSMenuItem(title: title, action: action, keyEquivalent: "")
            item.state = Settings.layout == layout ? .on : .off
            menu.addItem(item)
        }
        menu.addItem(.separator())
        let settings = NSMenuItem(title: "সেটিংস…", action: #selector(showSettings(_:)), keyEquivalent: "")
        settings.image = NSImage(systemSymbolName: "gearshape", accessibilityDescription: nil)
        menu.addItem(settings)
        let about = NSMenuItem(title: "নুকতা বাংলা সম্পর্কে…", action: #selector(showAbout(_:)), keyEquivalent: "")
        about.image = NSImage(systemSymbolName: "info.circle", accessibilityDescription: nil)
        menu.addItem(about)
        return menu
    }

    @objc func selectBijoy(_ sender: Any?) { switchLayout(to: .bijoy) }
    @objc func selectPhonetic(_ sender: Any?) { switchLayout(to: .phonetic) }

    private func switchLayout(to newLayout: Layout) {
        // Finish the word in progress with the layout it was typed in.
        commitAll(client())
        writer.forgetContext()
        Settings.layout = newLayout
        layout = newLayout
    }

    @objc func showSettings(_ sender: Any?) {
        SettingsWindow.shared.show()
    }

    @objc func showAbout(_ sender: Any?) {
        AboutWindow.shared.show()
    }

    // MARK: Keys

    override func recognizedEvents(_ sender: Any!) -> Int {
        Int(NSEvent.EventTypeMask([.keyDown, .leftMouseDown, .rightMouseDown]).rawValue)
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event, let client = sender as? Client else { return false }
        lastClient = client
        if layout != Settings.layout {
            // Picked in another app's menu.
            commitAll(client)
            layout = Settings.layout
        }

        guard event.type == .keyDown else {
            // A click may move the cursor: finish the word.
            commitAll(client)
            writer.forgetContext()
            return false
        }

        let handled: Bool
        switch layout {
        case .bijoy: handled = handleBijoy(event, client: client)
        case .phonetic: handled = handlePhonetic(event, client: client)
        }
        // Only how many: never which key (UsageStats).
        if handled { UsageStats.shared.count(layout.rawValue, enabled: Settings.sendUsageStats) }
        return handled
    }

    private func handleBijoy(_ event: NSEvent, client: Client) -> Bool {
        // Shortcuts (⌘C, ⌃A, ⌥…) go to the app untouched.
        if !event.modifierFlags.intersection([.command, .control, .option]).isEmpty {
            commitAll(client)
            writer.forgetContext()
            return false
        }

        if event.keyCode == KeyCodes.delete {
            guard let out = engine.backspace() else {
                writer.reset()
                writer.forgetContext()
                return false
            }
            if writer.apply(out, to: client) != nil {
                // Text under the cursor isn't ours any more: let the app delete normally.
                engine.reset()
                writer.reset()
                writer.forgetContext()
                return false
            }
            return true
        }

        if event.keyCode == KeyCodes.space && engine.isComposing {
            // The space goes in with the syllable, in one insert, not to the app as a key: an app
            // that takes the commit late (LibreOffice) would otherwise put the space inside the
            // marked text, and one that takes each insert late would apply the syllable over a
            // space inserted separately. Either way the space between words was lost.
            commitAll(client, trailing: " ")
            return true
        }

        let shift = event.modifierFlags.contains(.shift)
        let typed = KeyCodes.character(for: event.keyCode, shift: shift)
        // g after a finished letter (ম typed earlier, or the cursor moved there): the ্ shows on it
        // at once (ম্) if the app gives us the letter. Read only for g, and only when nothing is
        // being composed (the engine knows what it typed itself).
        engine.textBefore = typed == "g" && !engine.isComposing ? writer.scalarBeforeCursor(client) : nil
        guard let character = typed,
              let out = engine.process(character: character) else {
            // ↩ / ⇧↩ with marked text in WhatsApp: only finish the syllable. Passed on, the app
            // may make the new line before taking the letter, which then shows twice.
            let isEnter = event.keyCode == 36 || event.keyCode == 76
            if isEnter && writer.enterMustOnlyCommit {
                commitAll(client)
                return true
            }
            // Enter, Tab, arrows, punctuation…: finish the syllable, let the app handle the key.
            commitAll(client)
            if let text = event.characters, !text.isEmpty, text.unicodeScalars.allSatisfy(Self.isPrintable) {
                writer.noteAppTyped(text)
            } else {
                writer.forgetContext()
            }
            return false
        }

        if writer.apply(out, to: client) != nil {
            // The app can't rewrite text here: start a fresh (marked) syllable.
            engine.reset()
            writer.reset()
            if let retry = engine.process(character: character) {
                writer.apply(retry, to: client)
            }
        }
        return true
    }

    private func handlePhonetic(_ event: NSEvent, client: Client) -> Bool {
        let phonetic = Phonetic.shared
        phonetic.claim(self)
        let flags = event.modifierFlags
        let option = flags.contains(.option)

        // Shortcuts go to the app; ⌥⌫ (delete the whole word) is ours.
        let isWordDelete = option && event.keyCode == KeyCodes.delete
        guard flags.intersection([.command, .control]).isEmpty, !option || isWordDelete,
              let key = Self.phoneticKey(for: event) else {
            apply(phonetic.composer.commit(), to: client)
            return false
        }
        let out = phonetic.composer.handle(key)
        apply(out, to: client)
        return out.handled
    }

    private static func phoneticKey(for event: NSEvent) -> PhoneticComposer.Key? {
        let shift = event.modifierFlags.contains(.shift)
        switch event.keyCode {
        case 36, 76: return .enter
        case 53: return .escape
        case KeyCodes.delete: return .backspace(wholeWord: event.modifierFlags.contains(.option))
        case KeyCodes.space: return .space
        case 48: return .tab(backward: shift)
        case 123: return .left
        case 124: return .right
        case 125: return .down
        case 126: return .up
        // ⇧⌦ (fn ⇧ ⌫ on a laptop) forgets a learned word picked in the list; ⌦ alone is the app's.
        case 117 where shift: return .forgetWord
        default:
            return KeyCodes.character(for: event.keyCode, shift: shift).map { .character($0, shift: shift) }
        }
    }

    /// Puts a phonetic result into the app and updates the suggestion list.
    private func apply(_ out: PhoneticComposer.Output, to client: Client) {
        let notFound = NSRange(location: NSNotFound, length: 0)
        if !out.insert.isEmpty {
            // Replaces the marked text.
            client.insertText(out.insert, replacementRange: notFound)
            hasMarked = false
        }
        if !out.marked.isEmpty || hasMarked {
            let attributed = NSAttributedString(string: out.marked, attributes: [
                .underlineStyle: NSUnderlineStyle.single.rawValue,
            ])
            client.setMarkedText(attributed,
                                 selectionRange: NSRange(location: out.marked.utf16.count, length: 0),
                                 replacementRange: notFound)
            hasMarked = !out.marked.isEmpty
        }
        Phonetic.shared.updatePanel(for: client)
    }

    // MARK: Phonetic callbacks

    /// Another app took over phonetic typing while this one still had a word in progress.
    func phoneticTakenOver() {
        guard Phonetic.shared.composer.isComposing, let client = client() ?? lastClient else { return }
        apply(Phonetic.shared.composer.commit(), to: client)
    }

    /// A suggestion was clicked.
    func pickCandidate(at index: Int) {
        guard let client = client() ?? lastClient else { return }
        apply(Phonetic.shared.composer.commit(at: index), to: client)
    }

    /// Settings changed: the word in progress is about to be dropped.
    func clearComposition() {
        guard hasMarked, let client = client() ?? lastClient else { return }
        client.setMarkedText("", selectionRange: NSRange(location: 0, length: 0),
                             replacementRange: NSRange(location: NSNotFound, length: 0))
        hasMarked = false
    }

    // MARK: Helpers

    /// Excludes control characters and the function-key range (arrows, F-keys…).
    private static func isPrintable(_ scalar: Unicode.Scalar) -> Bool {
        scalar.value >= 0x20 && scalar.value != 0x7F && !(0xF700...0xF8FF).contains(scalar.value)
    }

    /// Finishes whatever is being composed, in either layout.
    /// `trailing` (Bijoy's space) goes into the app in the same insert as the syllable.
    private func commitAll(_ client: Client?, trailing: String = "") {
        let out = engine.commit()
        if let client, writer.apply(out, to: client, trailing: trailing) != nil, !trailing.isEmpty {
            // The writer gave up on this field before inserting: the space still goes in.
            client.insertText(trailing, replacementRange: NSRange(location: NSNotFound, length: 0))
            writer.noteAppTyped(trailing)
        }
        writer.reset()

        if let phonetic = Phonetic.loaded, phonetic.isOwner(self) {
            if phonetic.composer.isComposing, let client = client ?? lastClient {
                apply(phonetic.composer.commit(), to: client)
            }
            phonetic.panel.hide()
        }
    }
}

/// Physical key → character on a US layout, so both layouts work whatever ABC layout is underneath.
/// Keys a layout doesn't use (most punctuation in Bijoy) are passed through to the app.
enum KeyCodes {
    static let delete: UInt16 = 51
    static let space: UInt16 = 49

    private static let map: [UInt16: (Character, Character)] = [
        0: ("a", "A"), 1: ("s", "S"), 2: ("d", "D"), 3: ("f", "F"), 4: ("h", "H"),
        5: ("g", "G"), 6: ("z", "Z"), 7: ("x", "X"), 8: ("c", "C"), 9: ("v", "V"),
        11: ("b", "B"), 12: ("q", "Q"), 13: ("w", "W"), 14: ("e", "E"), 15: ("r", "R"),
        16: ("y", "Y"), 17: ("t", "T"), 31: ("o", "O"), 32: ("u", "U"), 34: ("i", "I"),
        35: ("p", "P"), 37: ("l", "L"), 38: ("j", "J"), 40: ("k", "K"), 45: ("n", "N"),
        46: ("m", "M"),
        18: ("1", "!"), 19: ("2", "@"), 20: ("3", "#"), 21: ("4", "$"), 23: ("5", "%"),
        22: ("6", "^"), 26: ("7", "&"), 28: ("8", "*"), 25: ("9", "("), 29: ("0", ")"),
        42: ("\\", "|"),
        27: ("-", "_"), 24: ("=", "+"), 33: ("[", "{"), 30: ("]", "}"), 41: (";", ":"),
        39: ("'", "\""), 43: (",", "<"), 47: (".", ">"), 44: ("/", "?"), 50: ("`", "~"),
        // The numeric pad's digits type what the top row's do (Bangla digits), with or without ⇧.
        // Its other keys (. + - * / = enter) stay the app's.
        82: ("0", "0"), 83: ("1", "1"), 84: ("2", "2"), 85: ("3", "3"), 86: ("4", "4"),
        87: ("5", "5"), 88: ("6", "6"), 89: ("7", "7"), 91: ("8", "8"), 92: ("9", "9"),
    ]

    static func character(for keyCode: UInt16, shift: Bool) -> Character? {
        guard let pair = map[keyCode] else { return nil }
        return shift ? pair.1 : pair.0
    }
}
