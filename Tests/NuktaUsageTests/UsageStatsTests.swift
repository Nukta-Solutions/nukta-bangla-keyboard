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
    func testPingHasExactlyTheServersEightFields() throws {
        let h = Harness()
        for _ in 0..<3 { h.stats.count("bijoy", enabled: true) }
        h.stats.count("phonetic", enabled: true)
        h.stats.pingIfDue(enabled: true, layout: "phonetic", version: "1.0.6")

        XCTAssertEqual(h.requests.count, 1)
        let request = h.requests[0]
        XCTAssertEqual(request.url, UsageStats.endpoint)
        XCTAssertEqual(request.httpMethod, "POST")
        XCTAssertEqual(request.value(forHTTPHeaderField: "Content-Type"), "application/json")
        let body = h.body()
        XCTAssertEqual(Set(body.keys), ["id", "platform", "version", "os", "arch", "layout", "bijoyKeys", "phoneticKeys"])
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
        XCTAssertEqual(body["bijoyKeys"] as? Int, 3)
        XCTAssertEqual(body["phoneticKeys"] as? Int, 1)
    }

    func testInstallIDIsKept() {
        let h = Harness()
        let id = h.stats.installID()
        XCTAssertEqual(h.stats.installID(), id)
        XCTAssertEqual(UsageStats(defaults: h.defaults) { _, _ in }.installID(), id)
    }

    func testNothingCountedOrSentWhileOff() {
        let h = Harness()
        for _ in 0..<100 { h.stats.count("bijoy", enabled: false) }
        XCTAssertEqual(h.stats.pending("bijoy"), 0)
        h.stats.pingIfDue(enabled: false, layout: "bijoy", version: "1.0.6")
        XCTAssertTrue(h.requests.isEmpty)
        XCTAssertNil(h.defaults.object(forKey: "usageID"))
    }

    func testTurningOffForgetsTheCounts() {
        let h = Harness()
        for _ in 0..<120 { h.stats.count("phonetic", enabled: true) }
        h.stats.clear()
        XCTAssertEqual(h.stats.pending("phonetic"), 0)
        XCTAssertEqual(UsageStats(defaults: h.defaults) { _, _ in }.pending("phonetic"), 0)
    }

    func testCountsSurviveARestart() {
        let h = Harness()
        for _ in 0..<7 { h.stats.count("bijoy", enabled: true) }
        h.stats.flush()
        XCTAssertEqual(UsageStats(defaults: h.defaults) { _, _ in }.pending("bijoy"), 7)
    }

    func testCountsResetOnlyOnSuccess() {
        let h = Harness()
        h.delivered = false
        for _ in 0..<5 { h.stats.count("bijoy", enabled: true) }
        let start = Date()
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6", now: start)
        XCTAssertEqual(h.requests.count, 1)
        XCTAssertEqual(h.stats.pending("bijoy"), 5)

        // A failure waits a day.
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6", now: start.addingTimeInterval(3600))
        XCTAssertEqual(h.requests.count, 1)

        h.delivered = true
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6", now: start.addingTimeInterval(UsageStats.day))
        XCTAssertEqual(h.requests.count, 2)
        XCTAssertEqual(h.body(1)["bijoyKeys"] as? Int, 5)
        XCTAssertEqual(h.stats.pending("bijoy"), 0)
    }

    func testKeysTypedWhileSendingWaitForTheNextPing() {
        let h = Harness()
        h.delivered = nil
        for _ in 0..<4 { h.stats.count("phonetic", enabled: true) }
        h.stats.pingIfDue(enabled: true, layout: "phonetic", version: "1.0.6")
        for _ in 0..<2 { h.stats.count("phonetic", enabled: true) }
        h.held?(true)
        XCTAssertEqual(h.stats.pending("phonetic"), 2)
    }

    func testCountsAreCappedForTheServer() {
        let h = Harness()
        h.defaults.set(UsageStats.maxKeys, forKey: "usageBijoyKeys")
        for _ in 0..<60 { h.stats.count("bijoy", enabled: true) }
        h.stats.pingIfDue(enabled: true, layout: "bijoy", version: "1.0.6")
        XCTAssertEqual(h.body()["bijoyKeys"] as? Int, UsageStats.maxKeys)
    }
}
