import Cocoa
import InputMethodKit
import os
import NuktaEngine

typealias Client = IMKTextInput & NSObjectProtocol

let log = Logger(subsystem: "com.nuktasolutions.inputmethod.NuktaBangla", category: "writer")

/// Applies engine output to the client app. The mode is chosen per syllable:
///
/// `.direct`: text goes straight into the document; reordering (কি, র্ম, আ…) rewrites the
/// last few characters with `insertText(_:replacementRange:)` after checking they are still
/// what we put there.
/// `.marked`: the syllable in progress is shown as (underlined) marked text and inserted once
/// finished. Used where earlier text can't be read back reliably: terminals, and editors like
/// Google Docs that move typed text out of the input field straight away.
struct ClientWriter {
    enum Mode { case direct, marked }
    enum Failure { case textChanged, unsupported }

    /// Apps known not to support replacementRange/attributedSubstring.
    static let markedModeBundleIDs: Set<String> = [
        "com.apple.Terminal",
        "com.googlecode.iterm2",
        "net.kovidgoyal.kitty",
        "com.mitchellh.ghostty",
        "dev.warp.Warp-Stable",
        "org.alacritty",
        "io.alacritty",
        "com.github.wez.wezterm",
    ]
    /// Apps that, handed Enter right after we commit marked text, may do the Enter first: the new
    /// line comes before the letter, and the marked letter stays too (ক, ⇧↩ after ম → "ক\nমম").
    /// Here Enter with marked text only commits; the next Enter is the app's.
    static let enterCommitsFirstBundleIDs: Set<String> = [
        "net.whatsapp.WhatsApp",
    ]
    /// Apps that can't report a cursor position, remembered for this login session.
    static var detectedMarkedModeBundleIDs: Set<String> = []
    /// Microsoft Office lays Bangla out itself and draws a dotted circle (ে◌) for a sign on the
    /// no-break space a waiting ি ে ৈ or a lone ্ shows on. There the sign is left out: the space
    /// alone shows (underlined) until the letter comes, so the key still changes the screen.
    static let officeBundleIDs: Set<String> = [
        "com.microsoft.Word",
        "com.microsoft.Powerpoint",
        "com.microsoft.Excel",
        "com.microsoft.Outlook",
    ]

    private var bundleID: String?
    /// The app is Microsoft Office (`officeBundleIDs`).
    private var isOffice = false
    /// The app never supports rewriting (terminal, or no cursor position).
    private var alwaysMarked = false
    /// A read-back failed while rewriting during this activation: stop trusting this field.
    private var untrusted = false
    private var syllableMode: Mode = .direct
    /// A ি ে ৈ waiting for the next key is on screen as marked text after the syllable
    /// (`Output.provisional`); the document holds only `shown`.
    private var karMarked = false
    /// Exactly what is currently in the document (or marked text) for the syllable in progress.
    private var shown = ""
    /// After a rewrite: where the cursor must be if the app really did it. Checked on the next key,
    /// because some editors (Facebook) accept the rewrite but just insert at the cursor.
    private var pendingRewriteCheck: Int?
    /// Last few characters we believe sit right before the cursor; empty when unknown.
    private var context = ""

    mutating func configure(for client: Client) {
        bundleID = client.bundleIdentifier()
        alwaysMarked = bundleID.map {
            Self.markedModeBundleIDs.contains($0) || Self.detectedMarkedModeBundleIDs.contains($0)
        } ?? false
        isOffice = bundleID.map(Self.officeBundleIDs.contains) ?? false
        untrusted = false
        shown = ""
        karMarked = false
        context = ""
        pendingRewriteCheck = nil
        let app = bundleID ?? "?", marked = alwaysMarked
        log.notice("activate \(app, privacy: .public) alwaysMarked=\(marked)")
    }

    /// Marked text is on screen in an app where Enter must not follow its commit straight away.
    var enterMustOnlyCommit: Bool {
        guard let bundleID, Self.enterCommitsFirstBundleIDs.contains(bundleID) else { return false }
        return karMarked || (syllableMode == .marked && !shown.isEmpty)
    }

    /// The syllable ended.
    mutating func reset() {
        shown = ""
    }

    /// The character just before the cursor, read from the app; nil when it has no cursor
    /// position, a selection, or doesn't give its text.
    func scalarBeforeCursor(_ client: Client) -> Unicode.Scalar? {
        let selection = client.selectedRange()
        guard selection.location != NSNotFound, selection.location > 0, selection.length == 0,
              let text = client.attributedSubstring(from: NSRange(location: selection.location - 1, length: 1))?.string
        else { return nil }
        return text.unicodeScalars.last
    }

    /// The cursor may have moved (arrows, Enter, click, shortcut…).
    mutating func forgetContext() {
        context = ""
        pendingRewriteCheck = nil
    }

    /// The app itself typed this (a key we passed through, like space or a comma).
    mutating func noteAppTyped(_ text: String) {
        remember(deleting: 0, inserting: text)
    }

    /// Returns nil on success. `trailing` (a space after a finished syllable) goes into the
    /// document in the same `insertText` as the syllable: an app that takes an insert late (as
    /// some word processors do) would otherwise apply the syllable over a separate space.
    @discardableResult
    mutating func apply(_ out: Output, to client: Client, trailing: String = "") -> Failure? {
        if let expected = pendingRewriteCheck {
            pendingRewriteCheck = nil
            let location = client.selectedRange().location
            if location != expected {
                return fail(.textChanged, "rewrite ignored (cursor \(location), expected \(expected))")
            }
        }
        // The ি ে ৈ waiting as marked text comes off: this key decides where it goes.
        if karMarked {
            client.setMarkedText("", selectionRange: NSRange(location: 0, length: 0),
                                 replacementRange: NSRange(location: NSNotFound, length: 0))
            karMarked = false
        }
        if shown.isEmpty {
            syllableMode = chooseMode(for: client)
        }
        switch syllableMode {
        case .marked:
            applyMarked(out, to: client, trailing: trailing)
            return nil
        case .direct:
            // The waiting kar, from its no-break space on, may yet be rewritten (j c c → কে, or
            // it goes to the next consonant), which some editors ignore: it is marked text, and
            // only what comes before it goes into the document.
            let scalars = out.visible.unicodeScalars
            guard out.provisional, let space = scalars.firstIndex(of: "\u{00A0}") else {
                return applyDirect(out, to: client, trailing: trailing)
            }
            let base = Output(committed: out.committed, display: out.display,
                              visible: String(scalars[..<space]))
            if let failure = applyDirect(base, to: client) { return failure }
            let kar = onScreen(String(scalars[space...]))
            client.setMarkedText(kar, selectionRange: NSRange(location: kar.utf16.count, length: 0),
                                 replacementRange: NSRange(location: NSNotFound, length: 0))
            karMarked = true
            return nil
        }
    }

    /// Before a syllable starts: can we see what we typed last? If not, the app isn't
    /// keeping our text where we can rewrite it, so compose this syllable as marked text.
    private mutating func chooseMode(for client: Client) -> Mode {
        if alwaysMarked || untrusted { return .marked }

        let selection = client.selectedRange()
        guard selection.location != NSNotFound else {
            alwaysMarked = true
            if let id = bundleID { Self.detectedMarkedModeBundleIDs.insert(id) }
            let app = bundleID ?? "?"
            log.notice("probe: no cursor position in \(app, privacy: .public) → marked for session")
            return .marked
        }
        guard !context.isEmpty else { return .direct }

        let tail = String(String.UnicodeScalarView(context.unicodeScalars.suffix(2)))
        let length = tail.utf16.count
        guard selection.length == 0, selection.location >= length else {
            log.notice("probe: selection \(selection.location),\(selection.length) can't hold context → marked")
            context = ""
            return .marked
        }
        let actual = client.attributedSubstring(from: NSRange(location: selection.location - length, length: length))?.string
        guard actual == tail else {
            log.notice("probe: read-back mismatch at \(selection.location) (got \(actual == nil ? "nil" : "\(actual!.utf16.count) units", privacy: .public)) → marked")
            context = ""
            return .marked
        }
        return .direct
    }

    private mutating func applyDirect(_ out: Output, to client: Client, trailing: String = "") -> Failure? {
        let edit = TextDiff.edit(from: shown, to: out.committed + out.visible)
        let notFound = NSRange(location: NSNotFound, length: 0)

        if edit.deleted.isEmpty {
            let text = edit.inserted + trailing
            if !text.isEmpty {
                client.insertText(text, replacementRange: notFound)
            }
            remember(deleting: 0, inserting: text)
            shown = TextDiff.remainder(of: shown + edit.inserted, after: out.committed)
            return nil
        }

        let deleteLength = edit.deleted.utf16.count
        let selection = client.selectedRange()
        guard selection.location != NSNotFound else {
            return fail(.unsupported, "no cursor position")
        }
        guard selection.length == 0, selection.location >= deleteLength else {
            return fail(.textChanged, "selection \(selection.location),\(selection.length) too short")
        }
        let range = NSRange(location: selection.location - deleteLength, length: deleteLength)
        guard let actual = client.attributedSubstring(from: range)?.string else {
            return fail(.unsupported, "read-back nil")
        }
        // String == uses canonical equivalence, so a client that normalises is fine.
        guard actual == edit.deleted else {
            return fail(.textChanged, "read-back mismatch")
        }
        let text = edit.inserted + trailing
        client.insertText(text, replacementRange: range)
        pendingRewriteCheck = range.location + text.utf16.count
        remember(deleting: edit.deleted.unicodeScalars.count, inserting: text)
        let doc = TextDiff.dropLast(edit.deleted.unicodeScalars.count, of: shown) + edit.inserted
        shown = TextDiff.remainder(of: doc, after: out.committed)
        return nil
    }

    private mutating func applyMarked(_ out: Output, to client: Client, trailing: String = "") {
        let notFound = NSRange(location: NSNotFound, length: 0)
        // `trailing` only comes with a commit, which leaves nothing marked after it.
        let text = out.committed + trailing
        if !text.isEmpty {
            client.insertText(text, replacementRange: notFound)
            remember(deleting: 0, inserting: text)
        }
        // `visible`, not `display`: a waiting kar would sit beside the previous letter.
        if !out.visible.isEmpty || (out.committed.isEmpty && !shown.isEmpty) {
            let marked = onScreen(out.visible)
            client.setMarkedText(
                marked,
                selectionRange: NSRange(location: marked.utf16.count, length: 0),
                replacementRange: notFound
            )
        }
        shown = out.visible
    }

    /// Marked text as this app should show it: in Office, without the signs that sit on a
    /// no-break space (see `officeBundleIDs`); `\u{00A0}ে` shows as `\u{00A0}`, `\u{00A0}েক্`
    /// as `\u{00A0}ক্`.
    private func onScreen(_ text: String) -> String {
        guard isOffice else { return text }
        var result = String.UnicodeScalarView()
        var afterSpace = false
        for scalar in text.unicodeScalars {
            if afterSpace, Self.isBanglaSign(scalar) { continue }
            afterSpace = scalar == "\u{00A0}"
            result.append(scalar)
        }
        return String(result)
    }

    /// A Bangla sign drawn on the letter before it: ঁ ং ঃ, a kar, ্, ৗ.
    private static func isBanglaSign(_ scalar: Unicode.Scalar) -> Bool {
        (0x0981...0x0983).contains(scalar.value) || (0x09BC...0x09D7).contains(scalar.value)
    }

    /// Rewriting failed mid-syllable: from now on this field gets marked text.
    private mutating func fail(_ failure: Failure, _ reason: String) -> Failure {
        let app = bundleID ?? "?"
        log.notice("rewrite failed in \(app, privacy: .public): \(reason, privacy: .public) → marked for this field")
        untrusted = true
        shown = ""
        context = ""
        pendingRewriteCheck = nil
        return failure
    }

    private mutating func remember(deleting count: Int, inserting text: String) {
        var scalars = Array(context.unicodeScalars)
        scalars.removeLast(min(count, scalars.count))
        scalars.append(contentsOf: text.unicodeScalars)
        context = String(String.UnicodeScalarView(scalars.suffix(8)))
    }
}
