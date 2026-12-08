import Foundation
import NuktaPhonetic

/// The keyboard layout, shared by every app and kept across restarts. Phonetic on a first
/// install; whatever the user picks after that.
enum Layout: String {
    case bijoy, phonetic
}

/// Where the suggestion list opens.
enum PopupPosition: String {
    case below, above
}

/// How the suggestions are laid out.
enum PopupDirection: String {
    case vertical, horizontal
}

/// User settings, stored in UserDefaults. Changing one posts `.nuktaSettingsChanged`.
enum Settings {
    private static let defaults = UserDefaults.standard

    static var layout: Layout {
        get { value("layout", default: .phonetic) }
        set { set("layout", newValue.rawValue) }
    }

    static var typingMode: TypingMode {
        get { value("typingMode", default: .phoneticFirst) }
        set { set("typingMode", newValue.rawValue) }
    }

    static var autocorrect: Bool {
        get { bool("autocorrect") }
        set { set("autocorrect", newValue) }
    }

    static var emoji: Bool {
        get { bool("emoji") }
        set { set("emoji", newValue) }
    }

    static var englishWord: Bool {
        get { bool("englishWord") }
        set { set("englishWord", newValue) }
    }

    static var colonIsBisarga: Bool {
        get { defaults.bool(forKey: "colonIsBisarga") }
        set { set("colonIsBisarga", newValue) }
    }

    static var popupPosition: PopupPosition {
        get { value("popupPosition", default: .below) }
        set { set("popupPosition", newValue.rawValue) }
    }

    static var popupDirection: PopupDirection {
        get { value("popupDirection", default: .horizontal) }
        set { set("popupDirection", newValue.rawValue) }
    }

    /// Look for a new version once a day (Updates.swift).
    static var autoUpdateCheck: Bool {
        get { bool("autoUpdateCheck") }
        set { set("autoUpdateCheck", newValue) }
    }

    /// ব্যবহারের ডাটা পাঠান: the anonymous daily usage ping (UsageStats). On unless turned off; off,
    /// nothing is sent.
    static var sendUsageStats: Bool {
        get { bool("sendUsageStats") }
        set { set("sendUsageStats", newValue) }
    }

    static var phoneticOptions: PhoneticOptions {
        var options = PhoneticOptions()
        options.mode = typingMode
        options.autocorrect = autocorrect
        options.emoji = emoji
        options.englishWord = englishWord
        options.colonIsBisarga = colonIsBisarga
        return options
    }

    /// Where riti and the pick memory keep what they learn.
    static var dataDirectory: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Nukta Bangla")
    }

    /// Brings over, once, the settings saved under the old com.asifmahmud bundle ID.
    static func migrateFromOldBundleID() {
        let old = "com.asifmahmud.inputmethod.NuktaBangla"
        guard let current = Bundle.main.bundleIdentifier, current != old,
              defaults.persistentDomain(forName: current) == nil,
              let saved = defaults.persistentDomain(forName: old) else { return }
        defaults.setPersistentDomain(saved, forName: current)
    }

    /// An older version's settings are here (read before this start writes any): the install is
    /// an update, not a new one. The usage keys don't count; they belong to this version.
    static var hasEarlierSettings: Bool {
        guard let id = Bundle.main.bundleIdentifier, let domain = defaults.persistentDomain(forName: id) else {
            return false
        }
        return domain.keys.contains { !$0.hasPrefix("usage") }
    }

    /// Saves the layout once, on the first start: ফোনেটিক for a new user. Saved, it never changes
    /// unless the user picks another, whatever later versions default to. Someone who typed with
    /// an older version (বিজয় then) gets বিজয় saved by the installer (scripts/package.sh) instead.
    static func saveFirstLayout() {
        if defaults.string(forKey: "layout") == nil {
            defaults.set(Layout.phonetic.rawValue, forKey: "layout")
        }
    }

    private static func value<T: RawRepresentable>(_ key: String, default fallback: T) -> T where T.RawValue == String {
        defaults.string(forKey: key).flatMap(T.init(rawValue:)) ?? fallback
    }

    /// Switches are on unless turned off.
    private static func bool(_ key: String) -> Bool {
        defaults.object(forKey: key) as? Bool ?? true
    }

    private static func set(_ key: String, _ value: Any) {
        defaults.set(value, forKey: key)
        NotificationCenter.default.post(name: .nuktaSettingsChanged, object: nil)
    }
}

extension Notification.Name {
    static let nuktaSettingsChanged = Notification.Name("NuktaSettingsChanged")
}
