import Foundation
import CRiti

/// Phonetic-first's memory: for a typed word, the list entry the user picked instead of the plain
/// transliteration, so it is selected next time.
///
/// It lives in the shared engine now (`riti-bridge/src/picks.rs`), the same code as Windows and
/// Linux, with the same file and format as before (`phonetic-first-picks.json`), so what installed
/// copies learned carries over. It reads the file again when it has been written elsewhere (the
/// settings forgetting everything, an import).
final class PickMemory {
    static let fileName = "phonetic-first-picks.json"

    /// What riti puts around a word (`"sonar,"`, `(ami)`…), so `sonar` and `sonar,` share a pick:
    /// riti's `META` (riti-bridge/riti/src/utility.rs), plus the quotes its smart quoting writes.
    private static let punctuation = CharacterSet(charactersIn: "-]~!@#%&*()_=+[{}'\";<>/?|.,।“”‘’")

    private let handle: OpaquePointer?

    init(directory: URL) {
        handle = directory.path.withCString { nukta_picks_new($0) }
    }

    deinit {
        nukta_picks_free(handle)
    }

    /// The remembered pick for `typed` (roman, as typed) after `previous`, trimmed of punctuation.
    /// A pick belongs to the word typed before it (nil at the start of a line): পড়ি picked for
    /// `pori` after বই comes back after বই only.
    func pick(for typed: String, after previous: String?) -> String? {
        guard let handle else { return nil }
        return CStrings.take(typed.withCString { typed in
            Self.withOptionalCString(previous) { nukta_picks_pick(handle, typed, $0) }
        })
    }

    func remember(_ picked: String, for typed: String, after previous: String?) {
        guard let handle else { return }
        picked.withCString { picked in
            typed.withCString { typed in
                Self.withOptionalCString(previous) { nukta_picks_remember(handle, picked, typed, $0) }
            }
        }
    }

    func forget(_ typed: String, after previous: String?) {
        guard let handle else { return }
        typed.withCString { typed in
            Self.withOptionalCString(previous) { nukta_picks_forget(handle, typed, $0) }
        }
    }

    private static func withOptionalCString<T>(_ text: String?, _ body: (UnsafePointer<CChar>?) -> T) -> T {
        guard let text else { return body(nil) }
        return text.withCString { body($0) }
    }

    static func trim(_ text: String) -> String {
        text.trimmingCharacters(in: punctuation)
    }

    /// The punctuation `trim` takes off the front and the back: `("(", "),")` for `(ami),`.
    static func affixes(_ text: String) -> (before: String, after: String) {
        let scalars = Array(text.unicodeScalars)
        guard let first = scalars.firstIndex(where: { !punctuation.contains($0) }),
              let last = scalars.lastIndex(where: { !punctuation.contains($0) })
        else { return (text, "") }
        var before = String.UnicodeScalarView(), after = String.UnicodeScalarView()
        before.append(contentsOf: scalars[..<first])
        after.append(contentsOf: scalars[(last + 1)...])
        return (String(before), String(after))
    }
}

/// Strings handed out by the shared engine's C functions.
enum CStrings {
    /// A string one of the C functions returned, freed here.
    static func take(_ pointer: UnsafeMutablePointer<CChar>?) -> String? {
        guard let pointer else { return nil }
        defer { nukta_string_free(pointer) }
        return String(cString: pointer)
    }

    /// A JSON value one of the C functions returned as text.
    static func json(_ pointer: UnsafeMutablePointer<CChar>?) -> Any? {
        take(pointer).flatMap { try? JSONSerialization.jsonObject(with: Data($0.utf8)) }
    }
}
