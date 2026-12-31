// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Conformite",
    platforms: [.macOS(.v13)],
    dependencies: [.package(path: "../NativeUI")],
    targets: [
        .executableTarget(
            name: "Conformite",
            dependencies: ["NativeUI", "NativeUITesting", "CNativeUI"].map { .product(name: $0, package: "NativeUI") })
    ]
)
