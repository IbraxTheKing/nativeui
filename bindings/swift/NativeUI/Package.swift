// swift-tools-version: 6.0
import PackageDescription

// Dossier de la bibliothèque native : celui du paquet livré, ou `NATIVEUI_LIB`.
let library = Context.environment["NATIVEUI_LIB"] ?? Context.packageDirectory + "/lib"

// Au lancement, elle est cherchée à côté du programme, puis dans ce dossier. Windows la cherche à
// côté du programme et dans `PATH`.
#if os(Windows)
let search = ["-L\(library)"]
#else
#if os(macOS)
let beside = "@executable_path"
#else
let beside = "$ORIGIN"
#endif
let search = ["-L\(library)"] + [beside, library].flatMap { ["-Xlinker", "-rpath", "-Xlinker", $0] }
#endif

let package = Package(
    name: "NativeUI",
    platforms: [.macOS(.v13)],
    products: [
        .library(name: "NativeUI", targets: ["NativeUI"]),
        // Application sans affichage et gestes simulés, pour les tests.
        .library(name: "NativeUITesting", targets: ["NativeUITesting"]),
        // L'interface C elle-même.
        .library(name: "CNativeUI", targets: ["CNativeUI"]),
    ],
    targets: [
        .systemLibrary(name: "CNativeUI"),
        .target(name: "NativeUI", dependencies: ["CNativeUI"], linkerSettings: [.unsafeFlags(search)]),
        .target(name: "NativeUITesting", dependencies: ["NativeUI", "CNativeUI"]),
    ]
)
