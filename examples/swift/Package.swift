// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Exemples",
    platforms: [.macOS(.v13)],
    // Dans votre projet : le chemin du paquet Swift déballé. Voir docs/ffi/swift.md.
    dependencies: [.package(path: "../../bindings/swift/NativeUI")],
    targets: [
        .executableTarget(name: "Bonjour", dependencies: [.product(name: "NativeUI", package: "NativeUI")]),
        .executableTarget(name: "Taches", dependencies: [.product(name: "NativeUI", package: "NativeUI")]),
    ]
)
