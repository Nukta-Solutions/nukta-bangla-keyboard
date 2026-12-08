import XCTest
@testable import NuktaUsage

/// A UsageStats with its own UserDefaults and a transport that records requests and answers
/// with `delivered` (nil: holds the answer until `answer` is called).
private final class Harness {
    let defaults: UserDefaults
    var requests: [URLRequest] = []
    var delivered: Bool? = true
    var held: ((Bool) -> Void)?
    lazy var stats = UsageStats(defaults: defaults) { [unowned self] request, done in
        requests.append(request)
        if let delivered { done(delivered) } else { held = done }
    }

    let suite: String

    init(_ name: String = #function) {
        suite = "NuktaUsageTests.\(name)"
        defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
    }

    // Leave nothing behind in ~/Library/Preferences.
    deinit { defaults.removePersistentDomain(forName: suite) }

    func body(_ index: Int = 0) -> [String: Any] {
        try! JSONSerialization.jsonObject(with: requests[index].httpBody!) as! [String: Any]
    }
}

final class UsageStatsTests: XCTestCase {
    func testPingHasExactlyTheServersSixFields() throws {
        let h = Harness()
        h.stats.pingIfDue(enabled: true, layout: "phonetic", version: "1.0.6")

        XCTAssertEqual(h.requests.count, 1)
        let request = h.requests[0]
        XCTAssertEqual(request.url, UsageStats.endpoint)
        XCTAssertEqual(request.httpMethod, "POST")
        XCTAssertEqual(request.value(forHTTPHeaderField: "Content-Type"), "application/json")
        let body = h.body()
        // No key counts, nor anything else.
        XCTAssertEqual(Set(body.keys), ["id", "platform", "version", "os", "arch", "layout"])
        // The shapes the server's parsePing checks.
        let id = try XCTUnwrap(body["id"] as? String)
        XCTAssertNotNil(id.range(of: "^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$",
                                 options: [.regularExpression, .caseInsensitive]))
        XCTAssertEqual(body["platform"] as? String, "macos")
        XCTAssertEqual(body["version"] as? String, "1.0.6")
        let os = try XCTUnwrap(body["os"] as? String)
        XCTAssertNotNil(os.range(of: "^[A-Za-z0-9 ._()+-]{1,64}$", options: .regularExpression))
        XCTAssertTrue(["arm64", "x86_64"].contains(body["arch"] as? String))
        XCTAssertEqual(body["layout"] as? String, "phonetic")
    }

    func testInstallIDIsKept() {
        let h = Harness()
        let id = h.stats.installID()
        XCTAssertEqual(h.stats.installID(), id)
        XCTAssertEqual(UsageStats(defaults: h.defaults) { _, _ in }.installID(), id)
    }

    func testNothingSentWhileOff() {
        let h = Harness()
        h.stats.pingIfDue(enabled: false, layout: "bijoy", version: "1.0.6")
        XCTAssertTrue(h.requests.isEmpty)
        XCTAssertNil(h.defaults.object(forKey: "usageID"))
    }

    func testOneTryADay() {
        let h = Harness()
        h.delivered = false
        let start = Date()
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6", now: start)
        XCTAssertEqual(h.requests.count, 1)
        // A failure waits a day.
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6", now: start.addingTimeInterval(3600))
        XCTAssertEqual(h.requests.count, 1)
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6", now: start.addingTimeInterval(UsageStats.day))
        XCTAssertEqual(h.requests.count, 2)
    }

    func testCountsKeptByAnOlderBuildAreRemoved() {
        let h = Harness()
        h.defaults.set(1520, forKey: "usageBijoyKeys")
        h.defaults.set(30, forKey: "usagePhoneticKeys")
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6")
        for key in UsageStats.oldCountKeys { XCTAssertNil(h.defaults.object(forKey: key)) }
        XCTAssertEqual(Set(h.body().keys), ["id", "platform", "version", "os", "arch", "layout"])
    }

    func testUninstallSignalHasOnlyIDPlatformAndVersion() throws {
        let h = Harness()
        let id = h.stats.installID()
        var finished = false
        h.stats.sendUninstall(enabled: true, version: "1.0.7") { finished = true }

        XCTAssertTrue(finished)
        XCTAssertEqual(h.requests.count, 1)
        XCTAssertEqual(h.requests[0].url, UsageStats.uninstallEndpoint)
        XCTAssertEqual(h.requests[0].httpMethod, "POST")
        let body = h.body()
        XCTAssertEqual(Set(body.keys), ["id", "platform", "version"])
        XCTAssertEqual(body["id"] as? String, id)
        XCTAssertEqual(body["platform"] as? String, "macos")
        XCTAssertEqual(body["version"] as? String, "1.0.7")
    }

    func testNoUninstallSignalWhileOffOrWithoutAnID() {
        let h = Harness()
        var finished = 0
        h.stats.sendUninstall(enabled: true, version: "1.0.7") { finished += 1 }
        XCTAssertNil(h.stats.savedID, "no id is made for the uninstall signal")
        _ = h.stats.installID()
        h.stats.sendUninstall(enabled: false, version: "1.0.7") { finished += 1 }
        XCTAssertEqual(h.requests.count, 0)
        XCTAssertEqual(finished, 2)
    }

    func testInstallSignalHasExactlyTheServersSixFields() throws {
        let h = Harness()
        h.stats.installIfDue(enabled: true, version: "1.0.6", earlier: { false })

        XCTAssertEqual(h.requests.count, 1)
        XCTAssertEqual(h.requests[0].url, UsageStats.installEndpoint)
        XCTAssertEqual(h.requests[0].httpMethod, "POST")
        let body = h.body()
        XCTAssertEqual(Set(body.keys), ["id", "platform", "version", "os", "arch", "upgrade"])
        XCTAssertNotNil(UUID(uuidString: body["id"] as! String))
        XCTAssertEqual(body["platform"] as? String, "macos")
        XCTAssertEqual(body["version"] as? String, "1.0.6")
        XCTAssertEqual(body["upgrade"] as? Bool, false)
        // A JSON boolean, not 0 or 1: the server turns anything else away.
        XCTAssertTrue(String(data: h.requests[0].httpBody!, encoding: .utf8)!.contains("\"upgrade\":false"))
    }

    func testInstallSignalGoesOnceAndSharesThePingsID() {
        let h = Harness()
        h.stats.installIfDue(enabled: true, version: "1.0.6", earlier: { false })
        h.stats.installIfDue(enabled: true, version: "1.0.6", earlier: { false })
        XCTAssertEqual(h.requests.count, 1)
        let id = h.body()["id"] as? String
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6")
        XCTAssertEqual(h.body(1)["id"] as? String, id)
    }

    func testAFailedInstallSignalIsTriedAgainSayingTheSame() {
        let h = Harness()
        h.delivered = false
        h.stats.installIfDue(enabled: true, version: "1.0.6", earlier: { true })
        h.delivered = true
        // By now this version's own settings are there: still decided as it was the first time.
        h.stats.installIfDue(enabled: true, version: "1.0.6", earlier: { false })
        h.stats.installIfDue(enabled: true, version: "1.0.6", earlier: { false })
        XCTAssertEqual(h.requests.count, 2)
        XCTAssertEqual(h.body(1)["upgrade"] as? Bool, true)
        XCTAssertEqual(h.body(1)["id"] as? String, h.body(0)["id"] as? String)
    }

    func testUpgradeIsDecidedAtTheFirstStart() {
        let h = Harness()
        XCTAssertTrue(h.stats.decideUpgrade(enabled: true, earlier: true))
        h.stats.installIfDue(enabled: true, version: "1.0.6", earlier: { false })
        XCTAssertEqual(h.body()["upgrade"] as? Bool, true)
    }

    func testNoInstallSignalWhileOff() {
        let h = Harness()
        var finished = 0
        h.stats.decideUpgrade(enabled: false, earlier: true)
        h.stats.installIfDue(enabled: false, version: "1.0.6", earlier: { true }) { finished += 1 }
        XCTAssertEqual(h.requests.count, 0)
        XCTAssertEqual(finished, 1)
        XCTAssertNil(h.stats.savedID)
        XCTAssertNil(h.defaults.object(forKey: "usageUpgrade"))
    }
}
