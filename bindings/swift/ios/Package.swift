// swift-tools-version: 6.0
import PackageDescription

// Le paquet livré pour iOS : les sources de ../NativeUI, et l'interface C dans un xcframework
// (tools/empaqueter_ios.py).
let package = Package(
    name: "NativeUI",
    platforms: [.iOS(.v17)],
    products: [
        .library(name: "NativeUI", targets: ["NativeUI"]),
        // Gestes simulés, pour les tests.
        .library(name: "NativeUITesting", targets: ["NativeUITesting"]),
    ],
    targets: [
        .binaryTarget(name: "CNativeUI", path: "NativeUI.xcframework"),
        .target(name: "NativeUI", dependencies: ["CNativeUI"]),
        .target(name: "NativeUITesting", dependencies: ["NativeUI", "CNativeUI"]),
    ]
)
