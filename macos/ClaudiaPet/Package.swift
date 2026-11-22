// swift-tools-version:5.10
import PackageDescription

let package = Package(
    name: "ClaudiaPet",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(
            name: "ClaudiaPet",
            path: "Sources/ClaudiaPet",
            linkerSettings: [.linkedFramework("Carbon")]
        ),
        .testTarget(
            name: "ClaudiaPetTests",
            dependencies: ["ClaudiaPet"],
            path: "Tests/ClaudiaPetTests"
        ),
    ]
)
