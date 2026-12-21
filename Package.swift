// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Huefletch",
    platforms: [.macOS(.v14)],
    products: [
        .library(name: "HuefletchCore", targets: ["HuefletchCore"]),
        .executable(name: "HuefletchApp", targets: ["HuefletchApp"]),
    ],
    targets: [
        .target(name: "HuefletchCore"),
        .executableTarget(name: "HuefletchApp", dependencies: ["HuefletchCore"]),
        .testTarget(name: "HuefletchCoreTests", dependencies: ["HuefletchCore"]),
    ]
)


#if os(macOS)
package.targets.append(.testTarget(name: "HuefletchAppTests", dependencies: ["HuefletchApp"]))
#endif
