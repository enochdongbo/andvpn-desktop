// swift-tools-version:5.5
import PackageDescription

let package = Package(
    name: "TunnelEngine",
    platforms: [.macOS(.v12), .iOS(.v15)],
    products: [.library(name: "WireGuardKit", targets: ["WireGuardKit"])],
    targets: [
        .target(name: "WireGuardKit", dependencies: ["WireGuardKitGo", "WireGuardKitC"]),
        .target(name: "WireGuardKitC", publicHeadersPath: "."),
        .target(
            name: "WireGuardKitGo",
            exclude: [
                "goruntime-boottime-over-monotonic.diff",
                "go.mod",
                "go.sum",
                "api-apple.go",
                "api-xray.go",
                "api-andvpn.go",
                "api-login.go",
                "loginvpn",
                "veepin",
                "Makefile",
            ],
            publicHeadersPath: ".",
            // Xcode builds libwg-go.a first; see ios/scripts/build-tunnel-engine.sh.
            linkerSettings: [.linkedLibrary("wg-go"), .linkedLibrary("resolv")]
        ),
    ]
)
