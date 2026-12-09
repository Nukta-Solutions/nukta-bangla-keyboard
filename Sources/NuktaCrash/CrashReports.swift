import Foundation
import Sentry

/// Crash reports (docs/usage-stats-plan.md in the nukta-bangla-stats repo, ঘ), with the same rules
/// as the Windows and Linux keyboards.
///
/// A keyboard has what the person typed in its memory when it crashes, so a report is a stack
/// trace and nothing else: which code, not which data.
///
/// - Only while "ব্যবহারের ডাটা পাঠান" is on, like the usage ping.
/// - No breadcrumbs, sessions, attachments, memory introspection or swizzling; nothing about the
///   person or the computer (`sendDefaultPii` off, no server name, no user, the project keeps no
///   IP).
/// - `scrub` runs on every event before it leaves: it drops every message and exception text
///   (a Swift `fatalError` or an NSException can carry a typed letter), registers, source lines and
///   variables, keeps only a few named context fields, and takes the user's name out of any path.
public enum CrashReports {
    /// nukta-bangla-macos in Sentry. A DSN can only send reports, not read them.
    public static let dsn =
        "https://c3e122c2c91c9e36cf3dec09ad75e28c@o4511507127336960.ingest.us.sentry.io/4512566459432961"

    private static var started = false

    /// Starts or stops reporting to follow the setting. Call it on start and whenever the setting
    /// changes.
    public static func follow(enabled: Bool, version: String, build: String) {
        if enabled, !started {
            SentrySDK.start { configure($0, version: version, build: build) }
            started = true
        } else if !enabled, started {
            SentrySDK.close()
            started = false
        }
    }

    /// Every option that decides what leaves the computer, set explicitly rather than trusting a
    /// default that a later SDK version may change.
    static func configure(_ options: Options, version: String, build: String) {
        options.dsn = dsn
        options.releaseName = "nukta-bangla@\(version)"
        options.dist = build
        options.environment = "production"
        options.enableCrashHandler = true
        options.enableUncaughtNSExceptionReporting = true
        options.enableMemoryIntrospection = false
        options.sendDefaultPii = false
        options.maxBreadcrumbs = 0
        options.enableAutoBreadcrumbTracking = false
        options.enableNetworkBreadcrumbs = false
        options.enableAutoSessionTracking = false
        options.enableAutoPerformanceTracing = false
        options.enableNetworkTracking = false
        options.enableFileIOTracing = false
        options.enableCoreDataTracing = false
        options.enableCaptureFailedRequests = false
        options.enableSwizzling = false
        options.enableAppHangTracking = false
        options.enableMetricKit = false
        options.enableScopePersistence = false
        options.enableLogs = false
        options.attachStacktrace = true
        options.maxAttachmentSize = 0
        options.sendClientReports = false
        options.beforeBreadcrumb = { _ in nil }
        options.beforeSend = { scrub($0) }
    }

    /// Context fields that may go: the system and app versions and the processor. Nothing else
    /// (no locale, time zone, memory, boot time or device name).
    static let keptContext: [String: Set<String>] = [
        "os": ["name", "version", "build", "kernel_version", "type"],
        "app": ["app_version", "app_build", "app_identifier", "type"],
        "device": ["arch", "type"],
    ]

    /// The event as it may leave the computer: stack traces, exception and signal types, the
    /// loaded images, and the few context fields above.
    public static func scrub(_ event: Event) -> Event {
        event.message = nil
        event.error = nil
        event.serverName = nil
        event.user = nil
        event.request = nil
        event.breadcrumbs = nil
        event.extra = nil
        event.tags = nil
        event.modules = nil
        event.transaction = nil
        event.context = event.context.map { context in
            var kept: [String: [String: Any]] = [:]
            for (name, fields) in context {
                guard let allowed = keptContext[name] else { continue }
                kept[name] = fields.filter { allowed.contains($0.key) }
            }
            return kept
        }
        for exception in event.exceptions ?? [] {
            exception.value = ""
            if let mechanism = exception.mechanism {
                mechanism.desc = nil
                mechanism.data = nil
                mechanism.helpLink = nil
                mechanism.meta?.error = nil
            }
            scrub(exception.stacktrace)
        }
        for thread in event.threads ?? [] {
            scrub(thread.stacktrace)
        }
        scrub(event.stacktrace)
        for image in event.debugMeta ?? [] {
            image.codeFile = image.codeFile.map(withoutUser)
        }
        return event
    }

    private static func scrub(_ stacktrace: SentryStacktrace?) {
        guard let stacktrace else { return }
        stacktrace.registers = [:]
        for frame in stacktrace.frames {
            frame.contextLine = nil
            frame.preContext = nil
            frame.postContext = nil
            frame.vars = nil
            frame.fileName = frame.fileName.map(withoutUser)
            frame.package = frame.package.map(withoutUser)
        }
    }

    /// A path with the user's folder name taken out: /Users/harun/x → /Users/~/x. An installed
    /// keyboard lives in /Library/Input Methods; only a build run from a home folder has one.
    public static func withoutUser(_ path: String) -> String {
        path.replacingOccurrences(of: #"/Users/[^/]+"#, with: "/Users/~", options: .regularExpression)
    }
}
