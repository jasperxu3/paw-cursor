// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "PawCursor",
    platforms: [.macOS(.v14)],
    products: [.executable(name: "paw-cursor", targets: ["PawCursor"])],
    targets: [
        .target(name: "PawCursorCore"),
        .executableTarget(name: "PawCursor", dependencies: ["PawCursorCore"]),
        .testTarget(name: "PawCursorCoreTests", dependencies: ["PawCursorCore"])
    ]
)
