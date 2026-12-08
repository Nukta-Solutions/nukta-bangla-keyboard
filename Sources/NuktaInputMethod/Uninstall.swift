import Carbon
import Cocoa
import NuktaUsage

/// নুকতা বাংলা আনইন্সটল করুন, at the bottom of সেটিংস. The Mac has no uninstaller of its own for an
/// input method (the .pkg only installs), so this is the way to remove it:
///
/// 1. A question, with বাতিল as the default and a tick that also removes the settings and what
///    the keyboard learned (off: they stay, for a later install).
/// 2. The Mac's own password dialog, with our line in it: the app is in /Library/Input Methods.
///    Cancelled there, nothing has changed.
/// 3. The app is deleted and the .pkg's receipt forgotten; our input sources are switched off
///    (English selected first), so they leave the input menu.
/// 4. The uninstall signal (only while ব্যবহারের ডাটা is on, 8 seconds at most), then the tick's
///    removal, then the website's form asking why opens, and this process ends.
enum Uninstall {
    /// The form asking why: only the version and the system go in the link.
    static var formURL: URL? {
        URL(string: "https://www.nuktasolutions.com/nukta-bangla-keyboard/feedback?kind=uninstall&v=\(Updates.current)&os=macos")
    }

    static func ask() {
        NSApp.activate(ignoringOtherApps: true)
        let alert = NSAlert()
        alert.window.appearance = NSAppearance(named: .darkAqua)
        alert.messageText = "নুকতা বাংলা আনইন্সটল করবেন?"
        alert.informativeText = "কিবোর্ডটা এই Mac থেকে সরে যাবে। এর জন্য Mac আপনার পাসওয়ার্ড চাইবে। পরে আবার চাইলে ওয়েবসাইট থেকে নামাতে পারবেন।"
        // বাতিল first: Return answers it, so nothing is removed by a stray keystroke.
        alert.addButton(withTitle: "বাতিল")
        let remove = alert.addButton(withTitle: "আনইন্সটল করুন")
        remove.hasDestructiveAction = true
        alert.showsSuppressionButton = true
        alert.suppressionButton?.title = "আমার সেটিংস আর কিবোর্ড যা শিখেছে, সেগুলোও মুছে দিন"
        alert.suppressionButton?.state = .off
        guard alert.runModal() == .alertSecondButtonReturn else { return }
        let wipe = alert.suppressionButton?.state == .on

        switch removeApp() {
        case .cancelled:
            return
        case .failed(let reason):
            let failed = NSAlert()
            failed.window.appearance = NSAppearance(named: .darkAqua)
            failed.messageText = "আনইন্সটল হলো না"
            failed.informativeText = "কিবোর্ডটা সরানো গেল না। আবার চেষ্টা করুন।"
            failed.runModal()
            log.error("uninstall failed: \(reason, privacy: .public)")
            return
        case .removed:
            break
        }
        switchOffInputSources()
        // The signal needs the install id, so it goes before the tick's removal.
        sendSignal {
            if wipe { removeData() }
            let done = NSAlert()
            done.window.appearance = NSAppearance(named: .darkAqua)
            done.messageText = "নুকতা বাংলা সরানো হয়েছে"
            done.informativeText = "ইনপুট মেনু থেকে পুরোপুরি সরে যাবে পরের বার লগ ইন করলে। ব্রাউজারে একটা ছোট ফর্ম খুলছে। কেন সরালেন জানালে আমাদের উপকার হবে, না চাইলে বন্ধ করে দিন।"
            if let url = formURL { NSWorkspace.shared.open(url) }
            done.runModal()
            exit(0)
        }
    }

    // MARK: Steps

    enum Result {
        case removed, cancelled, failed(String)
    }

    /// Deletes this app with administrator rights, through the Mac's password dialog.
    static func removeApp() -> Result {
        let command = "/bin/rm -rf \(shellQuoted(Bundle.main.bundlePath)); "
            + "/usr/sbin/pkgutil --forget com.nuktasolutions.inputmethod.NuktaBangla.pkg >/dev/null 2>&1; exit 0"
        let prompt = "নুকতা বাংলা সরাতে অনুমতি লাগবে। পাসওয়ার্ড দিন।"
        let source = "do shell script \(appleScriptQuoted(command)) with prompt \(appleScriptQuoted(prompt)) "
            + "with administrator privileges"
        var error: NSDictionary?
        NSAppleScript(source: source)?.executeAndReturnError(&error)
        guard let error else {
            return FileManager.default.fileExists(atPath: Bundle.main.bundlePath) ? .failed("still there") : .removed
        }
        // -128: the password dialog was cancelled.
        if (error[NSAppleScript.errorNumber] as? Int) == -128 { return .cancelled }
        return .failed(error[NSAppleScript.errorMessage] as? String ?? "\(error)")
    }

    /// Our input sources leave the input menu: English is selected first if one of ours is.
    static func switchOffInputSources() {
        guard let id = Bundle.main.bundleIdentifier else { return }
        let filter = [kTISPropertyBundleID as String: id] as CFDictionary
        guard let list = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource] else { return }
        if let english = TISCopyCurrentASCIICapableKeyboardLayoutInputSource()?.takeRetainedValue() {
            TISSelectInputSource(english)
        }
        for source in list { TISDisableInputSource(source) }
    }

    /// The uninstall signal, waited for 8 seconds at most; `then` runs once, on the main queue.
    static func sendSignal(then: @escaping () -> Void) {
        var called = false
        let once = {
            guard !called else { return }
            called = true
            then()
        }
        UsageStats.shared.sendUninstall(enabled: Settings.sendUsageStats, version: Updates.current, done: once)
        DispatchQueue.main.asyncAfter(deadline: .now() + 8, execute: once)
    }

    /// The tick: the settings and what riti and the pick memory learned.
    static func removeData() {
        try? FileManager.default.removeItem(at: Settings.dataDirectory)
        if let id = Bundle.main.bundleIdentifier {
            UserDefaults.standard.removePersistentDomain(forName: id)
            UserDefaults.standard.synchronize()
        }
    }

    static func shellQuoted(_ text: String) -> String {
        "'" + text.replacingOccurrences(of: "'", with: "'\\''") + "'"
    }

    static func appleScriptQuoted(_ text: String) -> String {
        "\"" + text.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"") + "\""
    }
}
