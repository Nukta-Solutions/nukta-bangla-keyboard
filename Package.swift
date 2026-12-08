// swift-tools-version:5.9
import PackageDescription
import Foundation

/// riti is a Rust static library built by scripts/build_riti.sh.
let ritiLibDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .appendingPathComponent("riti-bridge/lib").path

let package = Package(
    name: "NuktaBangla",
    platforms: [.macOS(.v13)],
    products: [
        .executable(name: "NuktaBangla", targets: ["NuktaInputMethod"]),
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
            dependencies: ["CRiti"],
            linkerSettings: [.unsafeFlags(["-L", ritiLibDir])]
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
    ]
)
