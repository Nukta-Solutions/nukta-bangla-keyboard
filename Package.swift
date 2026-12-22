// swift-tools-version:5.9
import PackageDescription
import Foundation

/// riti is a Rust static library built by scripts/build_riti.sh.
let ritiLibDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .appendingPathComponent("riti-bridge/lib").path

/// riti for iOS, built by scripts/build_riti_ios.sh. Declared only when built, so a macOS build
/// doesn't need it.
let hasRitiIOS = FileManager.default.fileExists(atPath: ritiLibDir + "/NuktaRiti.xcframework")
let ritiIOSTargets: [Target] = hasRitiIOS
    ? [.binaryTarget(name: "NuktaRiti", path: "riti-bridge/lib/NuktaRiti.xcframework")] : []
let ritiIOSDependencies: [Target.Dependency] = hasRitiIOS
    ? [.target(name: "NuktaRiti", condition: .when(platforms: [.iOS]))] : []

let package = Package(
    name: "NuktaBangla",
    platforms: [.macOS(.v13), .iOS(.v16)],
    products: [
        .executable(name: "NuktaBangla", targets: ["NuktaInputMethod"]),
        // For the iOS keyboard (the nukta-bangla-ios repo).
        .library(name: "NuktaEngine", targets: ["NuktaEngine"]),
        .library(name: "NuktaPhonetic", targets: ["NuktaPhonetic"]),
    ],
    targets: [
        .target(name: "NuktaEngine"),
        .target(name: "NuktaUsage"),
        // Crash reports (docs/usage-stats-plan.md in nukta-bangla-stats, ঘ). Sentry's static
        // framework alone, as sentry-cocoa 9.36.1's own Package.swift lists it: its package would
        // download every variant (about 900 MB) on each build.
        .binaryTarget(
            name: "Sentry",
            url: "https://github.com/getsentry/sentry-cocoa/releases/download/9.36.1/Sentry.xcframework.zip",
            checksum: "feb1eb5c335015ad2011c9ea83ef5a9efb53ed2e6b2fcc02170005d9b2cec1ac"
        ),
        .target(name: "NuktaCrash", dependencies: ["Sentry"], linkerSettings: [.linkedLibrary("c++")]),
        .systemLibrary(name: "CRiti", path: "Sources/CRiti"),
        .target(
            name: "NuktaPhonetic",
            dependencies: ["CRiti"] + ritiIOSDependencies,
            linkerSettings: [.unsafeFlags(["-L", ritiLibDir], .when(platforms: [.macOS]))]
        ),
        .executableTarget(
            name: "NuktaInputMethod",
            dependencies: ["NuktaEngine", "NuktaPhonetic", "NuktaUsage", "NuktaCrash"],
            linkerSettings: [.linkedFramework("InputMethodKit"), .linkedFramework("Carbon")]
        ),
        .testTarget(name: "NuktaEngineTests", dependencies: ["NuktaEngine"]),
        .testTarget(name: "NuktaPhoneticTests", dependencies: ["NuktaPhonetic"]),
        .testTarget(name: "NuktaUsageTests", dependencies: ["NuktaUsage"]),
        .testTarget(name: "NuktaCrashTests", dependencies: ["NuktaCrash"]),
    ] + ritiIOSTargets
)
