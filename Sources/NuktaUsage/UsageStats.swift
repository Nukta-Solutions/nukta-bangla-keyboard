import Foundation

/// Anonymous usage counts (docs/usage-stats-plan.md in the nukta-bangla-stats repo, গ), with the
/// same rules as the Windows and Linux keyboards.
///
/// - At most once a day the keyboard sends one ping: a random install id, the platform, version,
///   OS version and processor, the picked layout, and how many keys were typed in each layout
///   since the last ping that got through. Nothing else, ever: no typed text, no keys or their
///   order, no app names, no IP, machine name, user name or paths. The server rejects a ping with
///   any other field.
/// - Keys are only counted, per layout. The counts survive restarts and go back to zero only for
///   what a ping delivered (204). A failed ping is dropped silently and tried again a day later.
/// - "ব্যবহারের ডাটা পাঠান" off: nothing is counted, nothing is sent, and what was counted is gone.
public final class UsageStats {
    public static let shared = UsageStats()

    public static let endpoint = URL(string: "https://nukta-bangla-keyboard.nukta.app/ping")!
    /// How long between pings.
    public static let day: TimeInterval = 24 * 60 * 60
    /// The server's limit for one count.
    public static let maxKeys = 1_000_000
    /// Counted keys are written to UserDefaults in batches of this many, not on every key.
    static let flushEvery = 50

    /// Sends a request and reports whether the server answered 204. Swapped out in tests.
    public typealias Transport = (URLRequest, @escaping (Bool) -> Void) -> Void

    private let defaults: UserDefaults
    private let transport: Transport
    /// Keys counted since the last write to `defaults`.
    private var unsaved: [String: Int] = [:]
    /// A ping is in flight.
    private var sending = false

    public init(defaults: UserDefaults = .standard, transport: @escaping Transport = UsageStats.urlSession) {
        self.defaults = defaults
        self.transport = transport
    }

    // MARK: Counting

    /// One key typed with `layout` ("bijoy" or "phonetic"). Only the number is kept.
    public func count(_ layout: String, enabled: Bool) {
        guard enabled, Self.layouts.contains(layout) else { return }
        unsaved[layout, default: 0] += 1
        if unsaved.values.reduce(0, +) >= Self.flushEvery { flush() }
    }

    /// Writes the keys counted since the last write.
    public func flush() {
        for (layout, keys) in unsaved where keys > 0 {
            defaults.set(min(stored(layout) + keys, Self.maxKeys), forKey: Self.key(layout))
        }
        unsaved = [:]
    }

    /// The setting was turned off: forgets everything counted.
    public func clear() {
        unsaved = [:]
        for layout in Self.layouts { defaults.removeObject(forKey: Self.key(layout)) }
    }

    /// Keys counted in `layout` and not yet delivered.
    public func pending(_ layout: String) -> Int {
        min(stored(layout) + unsaved[layout, default: 0], Self.maxKeys)
    }

    // MARK: Pinging

    /// Sends the day's ping if a day has passed since the last try. Nothing while the setting is
    /// off, and nothing when this processor is neither arm64 nor x86_64.
    public func pingIfDue(enabled: Bool, layout: String, version: String, now: Date = Date()) {
        guard enabled, !sending else { return }
        if let last = defaults.object(forKey: "usageLastPing") as? Date, last <= now,
           now.timeIntervalSince(last) < Self.day { return }
        flush()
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
        transport(request) { [weak self] delivered in
            guard let self else { return }
            self.sending = false
            guard delivered else { return }
            // Only what was sent is taken off; keys typed meanwhile wait for the next ping.
            self.flush()
            for layout in Self.layouts {
                let sent = layout == "bijoy" ? ping.bijoyKeys : ping.phoneticKeys
                self.defaults.set(max(self.stored(layout) - sent, 0), forKey: Self.key(layout))
            }
        }
    }

    /// The ping as it would go now, or nil if the layout isn't one the server knows.
    public func makePing(layout: String, version: String, os: String, arch: String) -> Ping? {
        guard Self.layouts.contains(layout) else { return nil }
        return Ping(id: installID(), platform: "macos", version: version, os: os, arch: arch, layout: layout,
                    bijoyKeys: pending("bijoy"), phoneticKeys: pending("phonetic"))
    }

    /// Everything a ping says. The server accepts exactly these eight fields.
    public struct Ping: Equatable {
        public var id, platform, version, os, arch, layout: String
        public var bijoyKeys, phoneticKeys: Int
    }

    /// The ping's JSON body.
    public static func json(_ ping: Ping) throws -> Data {
        try JSONSerialization.data(withJSONObject: [
            "id": ping.id, "platform": ping.platform, "version": ping.version, "os": ping.os, "arch": ping.arch,
            "layout": ping.layout, "bijoyKeys": ping.bijoyKeys, "phoneticKeys": ping.phoneticKeys,
        ] as [String: Any], options: [.sortedKeys])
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

    // MARK: Storage

    static let layouts = ["bijoy", "phonetic"]

    private static func key(_ layout: String) -> String {
        layout == "bijoy" ? "usageBijoyKeys" : "usagePhoneticKeys"
    }

    private func stored(_ layout: String) -> Int {
        defaults.integer(forKey: Self.key(layout))
    }
}
