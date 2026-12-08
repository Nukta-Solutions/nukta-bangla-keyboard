import Foundation

/// Anonymous usage statistics (docs/usage-stats-plan.md in the nukta-bangla-stats repo, গ), with
/// the same rules as the Windows and Linux keyboards.
///
/// - At most once a day the keyboard sends one ping: a random install id, the platform, version,
///   OS version and processor, and the picked layout. Nothing else, ever: no typed text, no keys,
///   no count of keys, no app names, no IP, machine name, user name or paths. The server rejects
///   a ping with any other field.
/// - A failed ping is dropped silently and tried again a day later.
/// - "ব্যবহারের ডাটা পাঠান" off: nothing is sent.
public final class UsageStats {
    public static let shared = UsageStats()

    public static let endpoint = URL(string: "https://nukta-bangla-keyboard.nukta.app/ping")!
    /// The uninstall signal: one, as the keyboard is removed (`sendUninstall`).
    public static let uninstallEndpoint = URL(string: "https://nukta-bangla-keyboard.nukta.app/uninstall")!
    /// How long between pings.
    public static let day: TimeInterval = 24 * 60 * 60

    /// Sends a request and reports whether the server answered 204. Swapped out in tests.
    public typealias Transport = (URLRequest, @escaping (Bool) -> Void) -> Void

    private let defaults: UserDefaults
    private let transport: Transport
    /// A ping is in flight.
    private var sending = false

    /// Where a build before 2026-12-07 kept its key counts. Keys are no longer counted: these go.
    static let oldCountKeys = ["usageBijoyKeys", "usagePhoneticKeys"]

    public init(defaults: UserDefaults = .standard, transport: @escaping Transport = UsageStats.urlSession) {
        self.defaults = defaults
        self.transport = transport
        for key in Self.oldCountKeys { defaults.removeObject(forKey: key) }
    }

    // MARK: Pinging

    /// Sends the day's ping if a day has passed since the last try. Nothing while the setting is
    /// off, and nothing when this processor is neither arm64 nor x86_64.
    public func pingIfDue(enabled: Bool, layout: String, version: String, now: Date = Date()) {
        guard enabled, !sending else { return }
        if let last = defaults.object(forKey: "usageLastPing") as? Date, last <= now,
           now.timeIntervalSince(last) < Self.day { return }
        guard let arch = Self.arch,
              let ping = makePing(layout: layout, version: version, os: Self.osVersion, arch: arch),
              let body = try? Self.json(ping) else { return }
        // A try a day, whatever the answer: a failure waits for tomorrow.
        defaults.set(now, forKey: "usageLastPing")
        var request = URLRequest(url: Self.endpoint, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 15)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = body
        sending = true
        transport(request) { [weak self] _ in
            self?.sending = false
        }
    }

    /// The ping as it would go now, or nil if the layout isn't one the server knows.
    public func makePing(layout: String, version: String, os: String, arch: String) -> Ping? {
        guard Self.layouts.contains(layout) else { return nil }
        return Ping(id: installID(), platform: "macos", version: version, os: os, arch: arch, layout: layout)
    }

    /// Everything a ping says. The server accepts exactly these six fields.
    public struct Ping: Equatable {
        public var id, platform, version, os, arch, layout: String
    }

    /// The ping's JSON body.
    public static func json(_ ping: Ping) throws -> Data {
        try JSONSerialization.data(withJSONObject: [
            "id": ping.id, "platform": ping.platform, "version": ping.version, "os": ping.os, "arch": ping.arch,
            "layout": ping.layout,
        ], options: [.sortedKeys])
    }

    // MARK: Uninstalling

    /// The uninstall signal, once, as the keyboard is removed: the install id, the platform and
    /// this version, nothing more. Nothing while the setting is off, and nothing for an install
    /// that never sent a ping (no id is made for it). `done` is called on the main queue when the
    /// answer comes or nothing was sent.
    public func sendUninstall(enabled: Bool, version: String, done: @escaping () -> Void) {
        guard enabled, let id = savedID, let body = try? Self.uninstallJSON(id: id, version: version) else {
            return done()
        }
        var request = URLRequest(url: Self.uninstallEndpoint, cachePolicy: .reloadIgnoringLocalCacheData,
                                 timeoutInterval: 8)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = body
        transport(request) { _ in done() }
    }

    /// The uninstall signal's JSON body.
    public static func uninstallJSON(id: String, version: String) throws -> Data {
        try JSONSerialization.data(withJSONObject: ["id": id, "platform": "macos", "version": version],
                                   options: [.sortedKeys])
    }

    /// The install id kept so far, without making one.
    public var savedID: String? {
        guard let id = defaults.string(forKey: "usageID"), UUID(uuidString: id) != nil else { return nil }
        return id
    }

    /// This install's random id, made the first time it is needed and kept from then on. It says
    /// nothing about the computer or the person.
    public func installID() -> String {
        if let id = defaults.string(forKey: "usageID"), UUID(uuidString: id) != nil { return id }
        let id = UUID().uuidString
        defaults.set(id, forKey: "usageID")
        return id
    }

    // MARK: The system

    /// macOS's version: 14.5.0.
    public static var osVersion: String {
        let v = ProcessInfo.processInfo.operatingSystemVersion
        return "\(v.majorVersion).\(v.minorVersion).\(v.patchVersion)"
    }

    /// The processor, as the server names it.
    public static var arch: String? {
        #if arch(arm64)
        return "arm64"
        #elseif arch(x86_64)
        return "x86_64"
        #else
        return nil
        #endif
    }

    /// Sends with URLSession and answers on the main queue.
    public static func urlSession(_ request: URLRequest, _ done: @escaping (Bool) -> Void) {
        URLSession.shared.dataTask(with: request) { _, response, _ in
            let delivered = (response as? HTTPURLResponse)?.statusCode == 204
            DispatchQueue.main.async { done(delivered) }
        }.resume()
    }

    static let layouts = ["bijoy", "phonetic"]
}
