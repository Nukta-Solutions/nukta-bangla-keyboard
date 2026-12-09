import XCTest
import Sentry
@testable import NuktaCrash

final class CrashReportsTests: XCTestCase {
    /// An event with everything a crash report could carry that must never leave the computer.
    private func dirtyEvent() -> Event {
        let event = Event(level: .fatal)
        event.message = SentryMessage(formatted: "typed আমার")
        event.serverName = "Haruns-Mac-mini"
        event.user = User(userId: "harun")
        event.breadcrumbs = [Breadcrumb(level: .info, category: "key")]
        event.extra = ["text": "আমার"]
        event.tags = ["app": "com.apple.TextEdit"]
        event.context = [
            "os": ["name": "macOS", "version": "15.2", "build": "24C101"],
            "device": ["arch": "arm64", "memory_size": 17179869184, "boot_time": "2026-12-08"],
            "culture": ["locale": "bn_BD", "timezone": "Asia/Dhaka"],
            "app": ["app_version": "1.0.6", "app_build": "17", "device_app_hash": "abc"],
        ]

        let frame = Frame()
        frame.function = "Engine.process(character:)"
        frame.package = "/Users/harun/projects/NuktaBangla.app/Contents/MacOS/NuktaBangla"
        frame.fileName = "/Users/harun/projects/Engine.swift"
        frame.contextLine = "let typed = \"আমার\""
        frame.vars = ["typed": "আমার"]
        let stacktrace = SentryStacktrace(frames: [frame], registers: ["x0": "0x0000000009be"])

        let exception = Exception(value: "Fatal error: Unexpected character আ", type: "EXC_BREAKPOINT")
        exception.stacktrace = stacktrace
        let mechanism = Mechanism(type: "mach")
        mechanism.desc = "আমার"
        mechanism.data = ["text": "আমার"]
        exception.mechanism = mechanism
        event.exceptions = [exception]

        let image = DebugMeta()
        image.codeFile = "/Users/harun/projects/NuktaBangla.app/Contents/MacOS/NuktaBangla"
        event.debugMeta = [image]
        return event
    }

    func testScrubKeepsOnlyTheStackTraceAndTypes() {
        let event = CrashReports.scrub(dirtyEvent())
        XCTAssertNil(event.message)
        XCTAssertNil(event.serverName)
        XCTAssertNil(event.user)
        XCTAssertNil(event.breadcrumbs)
        XCTAssertNil(event.extra)
        XCTAssertNil(event.tags)

        let exception = event.exceptions![0]
        XCTAssertEqual(exception.type, "EXC_BREAKPOINT")
        XCTAssertEqual(exception.value, "")
        XCTAssertEqual(exception.mechanism?.type, "mach")
        XCTAssertNil(exception.mechanism?.desc)
        XCTAssertNil(exception.mechanism?.data)

        let stacktrace = exception.stacktrace!
        XCTAssertEqual(stacktrace.registers, [:])
        let frame = stacktrace.frames[0]
        XCTAssertEqual(frame.function, "Engine.process(character:)")
        XCTAssertNil(frame.contextLine)
        XCTAssertNil(frame.vars)
        XCTAssertEqual(frame.fileName, "/Users/~/projects/Engine.swift")
        XCTAssertEqual(frame.package, "/Users/~/projects/NuktaBangla.app/Contents/MacOS/NuktaBangla")
        XCTAssertEqual(event.debugMeta?[0].codeFile, "/Users/~/projects/NuktaBangla.app/Contents/MacOS/NuktaBangla")

        let context = event.context!
        XCTAssertEqual(Set(context.keys), ["os", "device", "app"])
        XCTAssertEqual(Set(context["device"]!.keys), ["arch"])
        XCTAssertEqual(Set(context["app"]!.keys), ["app_version", "app_build"])
    }

    func testNothingTypedSurvivesSerialization() throws {
        let event = CrashReports.scrub(dirtyEvent())
        let json = String(data: try JSONSerialization.data(withJSONObject: event.serialize()), encoding: .utf8)!
        for leaked in ["আ", "harun", "Haruns", "TextEdit", "bn_BD", "Dhaka", "0x0000000009be"] {
            XCTAssertFalse(json.contains(leaked), "\(leaked) in \(json)")
        }
    }

    func testOptionsLeaveNothingOn() {
        let options = Options()
        CrashReports.configure(options, version: "1.0.6", build: "17")
        XCTAssertEqual(options.releaseName, "nukta-bangla@1.0.6")
        XCTAssertFalse(options.sendDefaultPii)
        XCTAssertFalse(options.enableMemoryIntrospection)
        XCTAssertEqual(options.maxBreadcrumbs, 0)
        XCTAssertFalse(options.enableAutoSessionTracking)
        XCTAssertFalse(options.enableSwizzling)
        XCTAssertFalse(options.enableCaptureFailedRequests)
        XCTAssertTrue(options.enableCrashHandler)
        XCTAssertNotNil(options.beforeSend)
    }

    func testUserFolderIsTakenOutOfPaths() {
        XCTAssertEqual(CrashReports.withoutUser("/Users/harun/x/y"), "/Users/~/x/y")
        XCTAssertEqual(CrashReports.withoutUser("/Library/Input Methods/NuktaBangla.app"),
                       "/Library/Input Methods/NuktaBangla.app")
    }
}
