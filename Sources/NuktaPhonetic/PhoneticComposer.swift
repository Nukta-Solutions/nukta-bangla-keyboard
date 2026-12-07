import Foundation

/// Turns keys into Bangla with riti (Avro Phonetic), and keeps the suggestion list for the word in
/// progress. Pure logic, no AppKit: the input controller shows `Output` and `candidates`.
///
/// riti contexts are expensive, and each one rewrites riti's file of learned picks from its own
/// copy, so the app keeps one composer per process.
public final class PhoneticComposer {
    public enum Key: Equatable {
        /// A printable key, as on a US layout.
        case character(Character, shift: Bool)
        /// ⌫, or ⌥⌫ for the whole word.
        case backspace(wholeWord: Bool)
        case enter, escape, space
        case tab(backward: Bool)
        case up, down, left, right
        /// ⇧⌦: forget the selected word, if it is one the keyboard learned.
        case forgetWord
    }

    /// What one key does to the app's text.
    public struct Output: Equatable {
        /// Final text to insert, replacing the marked text.
        public var insert = ""
        /// Marked (underlined) text to show afterwards; "" = none.
        public var marked = ""
        /// False: the app must also handle the key (space, arrows…).
        public var handled = true

        public init(insert: String = "", marked: String = "", handled: Bool = true) {
            self.insert = insert
            self.marked = marked
            self.handled = handled
        }
    }

    public private(set) var options: PhoneticOptions
    /// ← → also move the selection (the list is a row).
    public var horizontalNavigation = false
    /// The list to show; empty = no list.
    public private(set) var candidates: [String] = []
    public private(set) var selectedIndex = 0
    /// What was typed (roman), shown above the list.
    public private(set) var auxiliary = ""

    /// A word is in progress.
    public var isComposing: Bool {
        !candidates.isEmpty || !lonely.isEmpty
    }

    private let directory: URL
    private var riti: RitiContext
    /// Phonetic-first only: a context with suggestions off, fed the same keys, whose (lonely) answer
    /// is the literal transliteration. riti's list contains it but doesn't say which entry it is.
    private var literalRiti: RitiContext?
    private let picks: PickMemory
    /// The user's shortcuts (`asw` → আসসালামু আলাইকুম), from the shared engine in riti-bridge.
    private let shortcuts: Shortcuts
    /// New words and word pairs the keyboard learns (riti-bridge/src/learning.rs).
    private let learning: Learning
    /// Learned words offered for what is typed, as they are in `candidates`.
    private var completions: [String] = []
    /// The word committed before the one being typed, when only a space came between them.
    private var previous: String?
    /// The word just committed: it becomes `previous` if a space follows.
    private var justCommitted: String?

    /// The word when riti gives no list (phonetic-only mode, a lone punctuation mark).
    private var lonely = ""
    /// For each candidate, its index in riti's own list (the order differs after filtering and
    /// moving the literal up). nil for the shortcut, which isn't riti's.
    private var ritiIndices: [Int?] = []
    /// Index in `candidates` of the user's shortcut for what was typed (always the first).
    private var shortcutIndex: Int?
    /// The shortcut was selected when a punctuation mark that keeps the selection was typed.
    private var keepShortcut = false
    /// Index in `candidates` of the literal transliteration, if it is there.
    private var literalIndex: Int?
    /// The literal transliteration of what was typed, from `literalRiti`.
    private var literal = ""
    /// The user moved the selection since the last key that went to riti.
    private var selectionMoved = false
    /// riti's file of learned picks as of our contexts' creation or our own last write to it.
    private var selectionStamp: [FileAttributeKey: Any]?

    /// Keys riti handles as punctuation: typed after the user moved the selection, riti keeps the
    /// selection instead of picking its own default (riti-bridge/riti/src/phonetic/method.rs).
    private static let selectionKeepers: Set<Character> = [".", "?", "!", ",", ":", ";", "-", "_", ")", "}", "]", "'", "\""]

    /// `directory`: where riti and the pick memory keep what they learn; created if missing.
    public init(options: PhoneticOptions, directory: URL) {
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        self.options = options
        self.directory = directory
        picks = PickMemory(directory: directory)
        shortcuts = Shortcuts(directory: directory)
        learning = Learning(directory: directory)
        (riti, literalRiti) = Self.makeContexts(options: options, directory: directory)
        selectionStamp = selectionModified()
    }

    /// riti's learned picks were rewritten elsewhere (the settings forgot everything, or imported
    /// a file): riti is made again, so it learns on top of them rather than writing its old copy
    /// back. Only between words; the input controller calls it when a client becomes active.
    public func reloadIfLearnedElsewhere() {
        guard !isComposing, !Self.sameStamp(selectionModified(), selectionStamp) else { return }
        literalRiti = nil
        (riti, literalRiti) = Self.makeContexts(options: options, directory: directory)
        selectionStamp = selectionModified()
    }

    private func selectionModified() -> [FileAttributeKey: Any]? {
        try? FileManager.default.attributesOfItem(atPath: directory.appendingPathComponent(RitiContext.userFiles[0]).path)
    }

    private static func sameStamp(_ a: [FileAttributeKey: Any]?, _ b: [FileAttributeKey: Any]?) -> Bool {
        (a?[.modificationDate] as? Date) == (b?[.modificationDate] as? Date)
            && (a?[.size] as? NSNumber) == (b?[.size] as? NSNumber)
    }

    /// A change to the mode, autocorrect or the English word rebuilds riti and drops the word in
    /// progress. Emoji and the colon apply from the next key.
    public func update(options newOptions: PhoneticOptions) {
        let rebuild = newOptions.mode != options.mode || newOptions.autocorrect != options.autocorrect
            || newOptions.englishWord != options.englishWord
        if rebuild {
            discard()
            literalRiti = nil
            (riti, literalRiti) = Self.makeContexts(options: newOptions, directory: directory)
            selectionStamp = selectionModified()
        }
        options = newOptions
    }

    public func handle(_ key: Key) -> Output {
        // Moving in the list (or Esc) while a word is typed stays within that word: the word before
        // it is still the previous one (বই, ↓ to পড়ি: the pick belongs after বই).
        let withinWord: Bool
        switch key {
        case .up, .down, .tab, .escape: withinWord = isComposing
        case .left, .right: withinWord = isComposing && horizontalNavigation
        default: withinWord = false
        }
        let out = handleKey(key)
        // Only a space keeps the last word as the one before the next; any other key that isn't
        // typing (Return, arrows, Esc…) starts afresh, after the word it committed has been learned.
        switch key {
        case .space:
            previous = justCommitted
            justCommitted = nil
        case .character, .backspace, .forgetWord:
            break
        case _ where withinWord:
            break
        default:
            previous = nil
            justCommitted = nil
        }
        return out
    }

    private func handleKey(_ key: Key) -> Output {
        switch key {
        case .character(let character, let shift):
            return type(character, shift: shift)
        case .backspace(let wholeWord):
            return backspace(wholeWord: wholeWord)
        case .enter:
            guard isComposing else { return Output(handled: false) }
            return commit()
        case .escape:
            guard isComposing else { return Output(handled: false) }
            discard()
            return Output()
        case .space:
            guard isComposing else { return Output(handled: false) }
            // The space goes in with the word, not to the app as a key: an app that takes the
            // commit late (LibreOffice) would otherwise put the space inside the marked text,
            // where the word then replaces it.
            var out = commit()
            out.insert += " "
            return out
        case .tab(let backward):
            return moveSelection(by: backward ? -1 : 1)
        case .down:
            return moveSelection(by: 1)
        case .up:
            return moveSelection(by: -1)
        case .left, .right:
            if horizontalNavigation { return moveSelection(by: key == .left ? -1 : 1) }
            return commitAndPass()
        case .forgetWord:
            guard isComposing else { return Output(handled: false) }
            forgetSelected()
            return Output(marked: marked)
        }
    }

    /// Commits the selected word (a click elsewhere, a switch to another app).
    public func commit() -> Output {
        guard isComposing else { return Output() }
        if candidates.isEmpty {
            let text = lonely
            endWord(learning: nil)
            return Output(insert: text)
        }
        return commit(at: selectedIndex)
    }

    /// Commits `candidates[index]` (a click in the list).
    public func commit(at index: Int) -> Output {
        guard candidates.indices.contains(index) else {
            return isComposing ? Output(marked: marked) : Output()
        }
        let text = candidates[index]
        let isShortcut = index == shortcutIndex
        let isLiteral = !literal.isEmpty && (index == literalIndex || PickMemory.trim(text) == PickMemory.trim(literal))
        let before = previous
        previous = nil
        // A shortcut is the user's own: nothing to remember or learn about it. A pick belongs to the
        // word before it (none at the start of a line): পড়ি after বই, not after কাপড়.
        if options.mode == .phoneticFirst, literalIndex != nil, !isShortcut {
            if isLiteral {
                picks.forget(auxiliary, after: before)
            } else if !Self.containsEmoji(text) {
                picks.remember(text, for: auxiliary, after: before)
            }
        }
        if !isShortcut {
            learning.committed(typed: auxiliary, word: text, literal: isLiteral, previous: options.wordPairs ? before : nil)
        }
        // A word with punctuation after it ends a phrase: it is no one's previous word.
        let word = PickMemory.trim(text)
        justCommitted = !isShortcut && word == text ? word : nil
        endWord(learning: options.mode == .smart ? ritiIndices[index] : nil)
        return Output(insert: text)
    }

    /// Drops the word in progress, with no output.
    public func discard() {
        endWord(learning: nil)
    }

    /// Any emoji, including a text symbol made to show as one (© + U+FE0F = ©️). Plain ©, digits,
    /// `#` and `*` (emoji only with U+FE0F or a keycap after them) are not.
    static func containsEmoji(_ text: String) -> Bool {
        text.unicodeScalars.contains { scalar in
            scalar.properties.isEmojiPresentation || scalar.value == 0xFE0F
                || (scalar.properties.isEmoji && scalar.value >= 0x2000)
        }
    }

    // MARK: Keys

    private func type(_ character: Character, shift: Bool) -> Output {
        if character == ":" && !options.colonIsBisarga {
            return Output(insert: commit().insert + ":")
        }

        if let digit = Self.asciiDigit(character) {
            if !isComposing {
                return Output(insert: Self.banglaDigit(digit))
            }
            if (1...9).contains(digit) {
                if !candidates.isEmpty, digit <= candidates.count {
                    return commit(at: digit - 1)
                }
                if candidates.isEmpty {
                    return Output(insert: commit().insert + Self.banglaDigit(digit))
                }
            }
        }

        guard let code = RitiContext.keycode(for: character) else {
            return commitAndPass()
        }

        // After the user moved the selection, punctuation keeps it: riti is told which entry it was.
        let keepSelection = selectionMoved && !candidates.isEmpty && Self.selectionKeepers.contains(character)
        if !keepSelection { selectionMoved = false }
        keepShortcut = keepSelection && shortcutIndex == selectedIndex
        let selection = keepSelection ? (ritiIndices[selectedIndex] ?? 0) : 0

        // riti only reports what was typed with a list; this keeps it for a lonely answer too.
        auxiliary.append(character)
        let suggestion = riti.key(code, shift: shift, selection: selection)
        if let literalRiti, case .lonely(let text) = literalRiti.key(code, shift: shift) {
            literal = text
        }
        show(suggestion, keptSelection: keepSelection)

        if !riti.isComposing {
            // riti ended the word itself: what it produced is final.
            let text = marked
            endWord(learning: nil)
            return Output(insert: text)
        }
        return Output(marked: marked)
    }

    private func backspace(wholeWord: Bool) -> Output {
        guard isComposing else { return Output(handled: false) }
        selectionMoved = false
        if wholeWord { auxiliary = "" } else if !auxiliary.isEmpty { auxiliary.removeLast() }
        let suggestion = riti.backspace(wholeWord: wholeWord)
        if let literalRiti {
            if case .lonely(let text) = literalRiti.backspace(wholeWord: wholeWord) {
                literal = text
            } else {
                literal = ""
            }
        }
        if suggestion == .empty || !riti.isComposing {
            endWord(learning: nil)
            return Output()
        }
        show(suggestion, keptSelection: false)
        return Output(marked: marked)
    }

    /// Up/down, Tab: move the selection, wrapping. With no list, the word is committed and the key
    /// goes to the app.
    private func moveSelection(by step: Int) -> Output {
        guard isComposing else { return Output(handled: false) }
        guard !candidates.isEmpty else { return commitAndPass() }
        selectedIndex = (selectedIndex + step + candidates.count) % candidates.count
        selectionMoved = true
        return Output(marked: marked)
    }

    private func commitAndPass() -> Output {
        var out = commit()
        out.handled = false
        return out
    }

    // MARK: State

    /// The marked text: the selected candidate, or the lonely text when there is no list.
    private var marked: String {
        candidates.indices.contains(selectedIndex) ? candidates[selectedIndex] : lonely
    }

    /// Builds the list from riti's answer.
    private func show(_ suggestion: RitiSuggestion, keptSelection: Bool) {
        switch suggestion {
        case .empty:
            clearList()
        case .lonely(let text):
            clearList()
            lonely = text
        case .list(let entries, let typed, let ritiSelection):
            lonely = ""
            auxiliary = typed
            buildList(entries, ritiSelection: ritiSelection, keptSelection: keptSelection)
        }
    }

    private func buildList(_ entries: [String], ritiSelection: Int, keptSelection: Bool) {
        var items = entries.enumerated().map { (text: $0.element, riti: $0.offset) }
        if !options.emoji {
            let plain = items.filter { !Self.containsEmoji($0.text) }
            if !plain.isEmpty { items = plain }
        }

        literalIndex = nil
        if options.mode == .phoneticFirst, !literal.isEmpty {
            let target = Self.straightened(literal)
            if let found = items.firstIndex(where: { Self.straightened($0.text) == target }) {
                items.insert(items.remove(at: found), at: 0)
                literalIndex = 0
            }
        }

        candidates = items.map(\.text)
        ritiIndices = items.map { $0.riti }
        shortcutIndex = nil
        completions = []
        guard !candidates.isEmpty else {
            selectedIndex = 0
            return
        }
        let ritiDefault = ritiIndices.firstIndex(of: ritiSelection) ?? 0

        var selection: Int
        if keptSelection || options.mode != .phoneticFirst {
            selection = ritiDefault
        } else if let literalIndex {
            selection = literalIndex
            if let pick = picks.pick(for: auxiliary, after: previous),
               let picked = candidates.firstIndex(where: { PickMemory.trim($0) == pick }) {
                selection = picked
            }
        } else {
            selection = ritiDefault
        }

        // Space must never commit an emoji nobody chose. A typed emoticon (`:)`) is exempt.
        if !keptSelection, auxiliary.first?.isLetter == true, Self.containsEmoji(candidates[selection]),
           let plain = candidates.firstIndex(where: { !Self.containsEmoji($0) }) {
            selection = plain
        }
        selectedIndex = selection
        addCompletions()
        addCorrections(keptSelection: keptSelection)
        addShortcut(keptSelection: keptSelection)
    }

    /// When what is typed spells no dictionary word, the words one slip of the fingers away
    /// (`bnagla` → বাংলা) come after the learned completions; what Space commits doesn't change,
    /// except that phonetic-first selects a correction picked here before.
    private func addCorrections(keptSelection: Bool) {
        guard options.mode != .phoneticOnly else { return }
        let found = Learning.corrections(for: auxiliary)
        guard !found.isEmpty else { return }
        let (before, after) = PickMemory.affixes(candidates[0])
        var at = 1 + completions.count
        for word in found where !candidates.contains(where: { PickMemory.trim($0) == word }) {
            at = min(at, candidates.count)
            candidates.insert(before + word + after, at: at)
            ritiIndices.insert(nil, at: at)
            if let index = literalIndex, index >= at { literalIndex = index + 1 }
            if selectedIndex >= at { selectedIndex += 1 }
            at += 1
        }
        if options.mode == .phoneticFirst, !keptSelection, selectedIndex == literalIndex,
           let pick = picks.pick(for: auxiliary, after: previous),
           let picked = candidates.firstIndex(where: { PickMemory.trim($0) == pick }) {
            selectedIndex = picked
        }
    }

    /// Learned words that what is typed begins (`raf` → রাফসান) come second, after the word Space
    /// would have committed anyway, which stays selected.
    private func addCompletions() {
        completions = []
        let (before, after) = PickMemory.affixes(candidates[0])
        var at = 1
        for word in learning.completions(for: auxiliary) where !candidates.contains(where: { PickMemory.trim($0) == word }) {
            let text = before + word + after
            candidates.insert(text, at: at)
            ritiIndices.insert(nil, at: at)
            if let index = literalIndex, index >= at { literalIndex = index + 1 }
            if selectedIndex >= at { selectedIndex += 1 }
            completions.append(text)
            at += 1
        }
    }

    /// ⇧⌦: forgets the selected word if the keyboard learned it. Offered only because it was
    /// learned (a completion), it leaves the list; typed as it transliterates, it stays there.
    private func forgetSelected() {
        guard candidates.indices.contains(selectedIndex) else { return }
        let text = candidates[selectedIndex]
        guard learning.forget(PickMemory.trim(text)), let position = completions.firstIndex(of: text) else { return }
        completions.remove(at: position)
        let index = selectedIndex
        candidates.remove(at: index)
        ritiIndices.remove(at: index)
        if let literal = literalIndex, literal > index { literalIndex = literal - 1 }
        if let shortcut = shortcutIndex, shortcut > index { shortcutIndex = shortcut - 1 }
        selectedIndex = min(literalIndex ?? shortcutIndex ?? 0, max(candidates.count - 1, 0))
    }

    /// The user's shortcut for what was typed, if any, goes first and is selected; what was first
    /// (in phonetic-first, the plain transliteration) is second. Punctuation typed around the code
    /// stays around the text (`asw,` → আসসালামু আলাইকুম,).
    private func addShortcut(keptSelection: Bool) {
        guard let text = shortcuts.text(for: PickMemory.trim(auxiliary)) else { return }
        let (before, after) = PickMemory.affixes(candidates[0])
        candidates.insert(before + text + after, at: 0)
        ritiIndices.insert(nil, at: 0)
        if let index = literalIndex { literalIndex = index + 1 }
        shortcutIndex = 0
        // After the user moved to another word, punctuation keeps that word.
        selectedIndex = keptSelection && !keepShortcut ? selectedIndex + 1 : 0
    }

    private func clearList() {
        candidates = []
        ritiIndices = []
        shortcutIndex = nil
        completions = []
        literalIndex = nil
        selectedIndex = 0
    }

    /// Ends the word in both contexts and resets. `learning`: riti index of the pick for riti to
    /// learn (smart mode).
    private func endWord(learning ritiIndex: Int?) {
        if let ritiIndex {
            riti.committed(index: ritiIndex)
            // riti may have rewritten its file of learned picks: that is our own change.
            selectionStamp = selectionModified()
        } else {
            riti.finish()
        }
        literalRiti?.finish()
        clearList()
        lonely = ""
        auxiliary = ""
        literal = ""
        selectionMoved = false
        keepShortcut = false
    }

    // MARK: Helpers

    private static func makeContexts(options: PhoneticOptions, directory: URL) -> (RitiContext, RitiContext?) {
        let main = RitiContext(directory: directory, suggestions: options.mode != .phoneticOnly,
                               englishWord: options.englishWord, autocorrect: options.autocorrect)
        let literal = options.mode == .phoneticFirst
            ? RitiContext(directory: directory, suggestions: false, englishWord: false, autocorrect: false)
            : nil
        return (main, literal)
    }

    /// riti's list has curly quotes where the literal transliteration has straight ones.
    private static func straightened(_ text: String) -> String {
        var result = ""
        for character in text {
            switch character {
            case "“", "”": result.append("\"")
            case "‘", "’": result.append("'")
            default: result.append(character)
            }
        }
        return result
    }

    private static func asciiDigit(_ character: Character) -> Int? {
        guard character.isASCII else { return nil }
        return character.wholeNumberValue
    }

    private static func banglaDigit(_ digit: Int) -> String {
        String(UnicodeScalar(0x09E6 + UInt32(digit))!)
    }
}
