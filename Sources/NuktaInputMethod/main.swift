import Cocoa
import InputMethodKit
import NuktaCrash
import NuktaUsage

let connectionName = Bundle.main.infoDictionary?["InputMethodConnectionName"] as? String
    ?? "com.nuktasolutions.inputmethod.NuktaBangla_Connection"

Settings.migrateFromOldBundleID()

// The .pkg's postinstall, as the person installing: sends the install signal (UsageStats) and
// quits, waiting 12 seconds at most. Nothing while ব্যবহারের ডাটা পাঠান is off.
if CommandLine.arguments.contains("--install-ping") {
    UsageStats.shared.installIfDue(enabled: Settings.sendUsageStats, version: Updates.current,
                                   earlier: { Settings.hasEarlierSettings }) { exit(0) }
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 12))
    exit(0)
}

// Crash reports (NuktaCrash) follow ব্যবহারের ডাটা পাঠান, now and whenever it changes.
func followCrashReports() {
    CrashReports.follow(enabled: Settings.sendUsageStats, version: Updates.current,
                        build: Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? "0")
}
followCrashReports()
NotificationCenter.default.addObserver(forName: .nuktaSettingsChanged, object: nil, queue: .main) { _ in
    followCrashReports()
}

// Whether this is an update is decided before this version saves anything (the first layout).
UsageStats.shared.decideUpgrade(enabled: Settings.sendUsageStats, earlier: Settings.hasEarlierSettings)
Settings.saveFirstLayout()
Fonts.register()
EnglishAtLogin.install()

// Kept alive for the lifetime of the process.
let server = IMKServer(name: connectionName, bundleIdentifier: Bundle.main.bundleIdentifier)

NSApplication.shared.run()
