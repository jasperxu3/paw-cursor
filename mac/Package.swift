// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "PawCursor",
    platforms: [.macOS(.v14)],
    products: [
        .executable(name: "paw-cursor", targets: ["PawCursor"]),
        .executable(name: "paw-cursor-app", targets: ["PawCursorApp"]),
        .executable(name: "paw-cursor-icon", targets: ["PawCursorIconGen"])
    ],
    targets: [
        .target(name: "PawCursorCore"),
        .target(name: "PawCursorKit", dependencies: ["PawCursorCore"]),
        .executableTarget(name: "PawCursor", dependencies: ["PawCursorCore", "PawCursorKit"]),
        .executableTarget(name: "PawCursorApp", dependencies: ["PawCursorCore", "PawCursorKit"]),
        .executableTarget(name: "PawCursorIconGen", dependencies: ["PawCursorCore"]),
        .testTarget(name: "PawCursorCoreTests", dependencies: ["PawCursorCore"]),
        .testTarget(name: "PawCursorKitTests", dependencies: ["PawCursorCore", "PawCursorKit"])
    ]
)
