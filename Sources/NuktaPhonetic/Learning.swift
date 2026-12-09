import Foundation
import CRiti

/// What the keyboard learns as the user types, from the shared engine (`riti-bridge/src/learning.rs`),
/// the same code and file (`learned.json`) as Windows and Linux.
///
/// - New words: a word the dictionary doesn't have, typed twice as it transliterates, is offered as
///   a completion of what is typed (`raf` → রাফসান).
/// - Word pairs: which word follows which, for later features.
/// - Control: how much has been learned, forgetting everything, and exporting it all (with the
///   shortcuts) to one file, or importing such a file.
public final class Learning {
    /// One new word the keyboard has seen.
    public struct Word: Equatable {
        public let word: String
        public let roman: String
        public let count: Int
        /// Offered as a suggestion (typed twice or more).
        public let learned: Bool
    }

    /// How much has been learned.
    public struct Summary: Equatable {
        public var learned = 0
        public var learning = 0
        public var pairs = 0
        public var picks = 0
        public var shortcuts = 0

        // Spelled out because the built-in one is internal, and the app (another module) needs Summary().
        public init(learned: Int = 0, learning: Int = 0, pairs: Int = 0, picks: Int = 0, shortcuts: Int = 0) {
            self.learned = learned
            self.learning = learning
            self.pairs = pairs
            self.picks = picks
            self.shortcuts = shortcuts
        }
    }

    /// What an import brought in.
    public struct ImportReport {
        public let words: Int
        public let pairs: Int
        public let picks: Int
        public let shortcuts: Int
        /// Shortcuts whose code is here already with another text: the one here stays until the
        /// user picks.
        public let conflicts: [(code: String, here: String, file: String)]
    }

    private let handle: OpaquePointer?

    public init(directory: URL) {
        handle = directory.path.withCString { nukta_learning_new($0) }
    }

    deinit {
        nukta_learning_free(handle)
    }

    /// A word was committed. `literal`: it is the plain transliteration of `typed`; `previous`:
    /// the word committed just before it in the same run of text.
    func committed(typed: String, word: String, literal: Bool, previous: String?) {
        guard let handle else { return }
        typed.withCString { typed in
            word.withCString { word in
                if let previous {
                    previous.withCString { nukta_learning_committed(handle, typed, word, literal, $0) }
                } else {
                    nukta_learning_committed(handle, typed, word, literal, nil)
                }
            }
        }
    }

    /// Learned words that what is typed begins, the most used first.
    func completions(for typed: String) -> [String] {
        guard let handle else { return [] }
        return CStrings.json(typed.withCString { nukta_learning_completions(handle, $0) }) as? [String] ?? []
    }

    /// Dictionary words one slip of the fingers away from what was typed (`bnagla` → বাংলা), the
    /// likeliest first; none when it spells a dictionary word already. Nothing is learned for it.
    static func corrections(for typed: String) -> [String] {
        CStrings.json(typed.withCString { nukta_typo_corrections($0) }) as? [String] ?? []
    }

    /// Forgets a new word and its pairs. True if it was there.
    @discardableResult
    public func forget(_ word: String) -> Bool {
        guard let handle else { return false }
        return word.withCString { nukta_learning_forget(handle, $0) }
    }

    /// Every new word, the most used first.
    public var words: [Word] {
        guard let handle, let list = CStrings.json(nukta_learning_words(handle)) as? [[String: Any]] else { return [] }
        return list.compactMap { entry in
            guard let word = entry["word"] as? String, let roman = entry["roman"] as? String,
                  let count = entry["count"] as? Int else { return nil }
            return Word(word: word, roman: roman, count: count, learned: entry["learned"] as? Bool ?? false)
        }
    }

    // MARK: Control

    public static func summary(directory: URL) -> Summary {
        guard let map = CStrings.json(directory.path.withCString { nukta_data_summary($0) }) as? [String: Int] else {
            return Summary()
        }
        return Summary(learned: map["learned"] ?? 0, learning: map["learning"] ?? 0, pairs: map["pairs"] ?? 0,
                       picks: map["picks"] ?? 0, shortcuts: map["shortcuts"] ?? 0)
    }

    /// Forgets everything learned; the shortcuts stay. True if it all went.
    @discardableResult
    public static func clear(directory: URL) -> Bool {
        directory.path.withCString { nukta_data_clear($0) }
    }

    /// Everything learned and the shortcuts, as the text of one file.
    public static func export(directory: URL) -> String {
        CStrings.take(directory.path.withCString { nukta_data_export($0) }) ?? ""
    }

    /// Merges an export file's text into what is here; nil if it isn't one.
    public static func importFile(_ text: String, directory: URL) -> ImportReport? {
        let report = directory.path.withCString { directory in text.withCString { nukta_data_import(directory, $0) } }
        guard let map = CStrings.json(report) as? [String: Any] else { return nil }
        let conflicts = (map["conflicts"] as? [[String: String]] ?? []).compactMap { entry -> (code: String, here: String, file: String)? in
            guard let code = entry["code"], let here = entry["here"], let file = entry["file"] else { return nil }
            return (code: code, here: here, file: file)
        }
        return ImportReport(words: map["words"] as? Int ?? 0, pairs: map["pairs"] as? Int ?? 0,
                            picks: map["picks"] as? Int ?? 0, shortcuts: map["shortcuts"] as? Int ?? 0,
                            conflicts: conflicts)
    }
}
