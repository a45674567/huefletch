import Foundation
import Testing
@testable import HuefletchApp

@MainActor
struct PluginLaunchTests {
    @Test func launchServicesSuccess() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let app = try makeLaunchProbe(in: folder)
        let installer = PluginInstaller(environment: [:])

        await installer.openLightroom(at: app)
        MainActor.preconditionIsolated()
        guard case .finished = installer.phase else {
            Issue.record("Launch did not finish: \(installer.phase)")
            return
        }

        // Even a successful reopen must not erase a failed installation.
        await installer.openLightroom(at: app, afterInstall: .failed("Install failed."))
        #expect(installer.phase == .failed("Install failed. Lightroom Classic was reopened."))
    }

    @Test func launchServicesFailure() async {
        let missing = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString + ".app")
        let installer = PluginInstaller(environment: [:])
        await installer.openLightroom(at: missing, afterInstall: .failed("Install failed."))
        MainActor.preconditionIsolated()
        guard case .failed(let message) = installer.phase else {
            Issue.record("A missing app must report a launch failure")
            return
        }
        #expect(message.hasPrefix("Install failed. Could not open Lightroom Classic:"))
        #expect(!installer.isWorking)
    }

    /// Use real Launch Services without opening Lightroom or any user documents.
    /// The temporary, windowless app exits on its own even if the test fails.
    private func makeLaunchProbe(in folder: URL) throws -> URL {
        let app = folder.appending(path: "LaunchProbe.app")
        let contents = app.appending(path: "Contents")
        let bin = contents.appending(path: "MacOS")
        try FileManager.default.createDirectory(at: bin, withIntermediateDirectories: true)
        let info: [String: Any] = [
            "CFBundleIdentifier": "org.huefletch.probe." + UUID().uuidString,
            "CFBundleExecutable": "LaunchProbe", "CFBundlePackageType": "APPL", "LSUIElement": true
        ]
        try PropertyListSerialization.data(fromPropertyList: info, format: .xml, options: 0)
            .write(to: contents.appending(path: "Info.plist"))
        let source = folder.appending(path: "main.swift")
        try """
        import AppKit
        let app = NSApplication.shared
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { NSApp.terminate(nil) }
        app.run()
        """.write(to: source, atomically: true, encoding: .utf8)
        let compiler = Process()
        compiler.executableURL = URL(fileURLWithPath: "/usr/bin/swiftc")
        compiler.arguments = [source.path, "-o", bin.appending(path: "LaunchProbe").path]
        try compiler.run()
        compiler.waitUntilExit()
        try #require(compiler.terminationStatus == 0)
        return app
    }
}
