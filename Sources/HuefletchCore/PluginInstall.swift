import CryptoKit
import Darwin
import Foundation

/// Where the Lightroom Classic plug-in lives and where replaced copies go.
public enum PluginInstallLayout {
    public static let bundleName = "Huefletch.lrplugin"
    static let backupPrefix = "Huefletch.lrplugin.backup-"

    /// Lightroom Classic's per-user plug-in folder (same for every version and language).
    public static func modulesDirectory(home: URL) -> URL {
        home.appending(path: "Library/Application Support/Adobe/Lightroom/Modules", directoryHint: .isDirectory)
    }

    /// Replaced plug-ins are kept here, OUTSIDE Modules: Lightroom scans that
    /// folder, and two plug-ins with the same identifier disable each other.
    public static func backupDirectory(home: URL) -> URL {
        home.appending(path: "Library/Application Support/Huefletch/plugin-backups", directoryHint: .isDirectory)
    }

    static func backupName(for date: Date, timeZone: TimeZone = .current) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = timeZone
        formatter.dateFormat = "yyyyMMdd-HHmmss"
        return backupPrefix + formatter.string(from: date)
    }
}

/// How the installed plug-in compares with the one shipped inside the app.
public enum PluginInstallStatus: Equatable, Sendable {
    /// No Huefletch plug-in in Lightroom's Modules folder.
    case notInstalled
    /// The installed copy is older (or unreadable): offer "Update".
    case outdated(installed: SemanticVersion?, bundled: SemanticVersion)
    /// Same version but different files (a development build): offer "Reinstall".
    case modified(SemanticVersion)
    case upToDate(SemanticVersion)
    /// The installed copy is newer than this app's (an older app was opened).
    case newerInstalled(installed: SemanticVersion, bundled: SemanticVersion)

    public var needsAction: Bool {
        switch self {
        case .notInstalled, .outdated, .modified: true
        case .upToDate, .newerInstalled: false
        }
    }

    /// The app replaces the installed plug-in by itself whenever Lightroom is
    /// closed: only an older copy of Huefletch's own plug-in. A missing one is
    /// installed by the user (first-run guide), and a copy changed by hand or
    /// newer is never touched.
    public var updatesAutomatically: Bool {
        if case .outdated(.some, _) = self { true } else { false }
    }

    static func compare(
        installed: SemanticVersion?,
        installedExists: Bool,
        bundled: SemanticVersion,
        sameContents: Bool
    ) -> PluginInstallStatus {
        guard installedExists else { return .notInstalled }
        guard let installed else { return .outdated(installed: nil, bundled: bundled) }
        if installed < bundled { return .outdated(installed: installed, bundled: bundled) }
        if bundled < installed { return .newerInstalled(installed: installed, bundled: bundled) }
        return sameContents ? .upToDate(bundled) : .modified(bundled)
    }
}

public struct PluginBackup: Sendable, Equatable, Identifiable {
    public let id: String
    public let version: SemanticVersion
    fileprivate let digest: String
    public var savedAt: Date? {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyyMMdd-HHmmss"
        return formatter.date(from: String(id.dropFirst(PluginInstallLayout.backupPrefix.count).prefix(15)))
    }
}

/// Installs, updates and removes the plug-in with plain file operations.
/// Nothing is ever deleted: a replaced or removed copy is moved to the backup
/// folder. Callers must make sure Lightroom Classic is not running.
public struct PluginInstallOperation: Sendable {
    public let source: URL
    public let modulesDirectory: URL
    public let backupDirectory: URL

    public init(source: URL, modulesDirectory: URL, backupDirectory: URL) {
        self.source = source
        self.modulesDirectory = modulesDirectory
        self.backupDirectory = backupDirectory
    }

    public var destination: URL {
        modulesDirectory.appending(path: PluginInstallLayout.bundleName, directoryHint: .isDirectory)
    }

    /// True for a real folder and for a symbolic link (even a broken one, as
    /// developers sometimes link a working copy): both occupy the slot.
    public var isInstalled: Bool { Self.exists(destination) }

    /// `fileExists` follows links, so a dangling link would look absent and
    /// then block `moveItem`. Checking the link itself avoids that.
    static func exists(_ url: URL) -> Bool {
        (try? FileManager.default.attributesOfItem(atPath: url.path)) != nil
    }

    var bundledVersion: SemanticVersion? { Self.version(ofPlugin: source) }
    var installedVersion: SemanticVersion? { Self.version(ofPlugin: destination) }

    public func status() throws -> PluginInstallStatus {
        guard let bundled = bundledVersion, let digest = Self.fingerprint(ofPlugin: source) else {
            throw PluginInstallError.bundledPluginUnreadable(source)
        }
        guard isInstalled else { return .notInstalled }
        let installed = Self.fingerprint(ofPlugin: destination)
        return PluginInstallStatus.compare(
            installed: installed == nil ? nil : installedVersion,
            installedExists: true, bundled: bundled, sameContents: installed == digest
        )
    }

    /// Never replace a custom build, a developer symlink or an unknown older
    /// version automatically. Explicit installs still preserve the old copy.
    public var canUpdateAutomatically: Bool {
        guard (try? status())?.updatesAutomatically == true,
              let digest = Self.fingerprint(ofPlugin: destination) else { return false }
        return Self.previousBuilds.contains(digest)
    }

    /// Ignore unrecognized code in the backup folder. Keep it available in Finder.
    public func backups() throws -> [PluginBackup] {
        guard Self.exists(backupDirectory) else { return [] }
        let files = try FileManager.default.contentsOfDirectory(at: backupDirectory, includingPropertiesForKeys: nil)
        let current = Self.fingerprint(ofPlugin: source)
        return files.compactMap { item -> PluginBackup? in
            let name = item.lastPathComponent
            guard name.hasPrefix(PluginInstallLayout.backupPrefix),
                  let version = Self.version(ofPlugin: item),
                  let digest = Self.fingerprint(ofPlugin: item),
                  digest == current || Self.previousBuilds.contains(digest) else { return nil }
            return PluginBackup(id: name, version: version, digest: digest)
        }.sorted { $0.id.compare($1.id, options: .numeric) == .orderedDescending }
    }

    @discardableResult
    public func restore(_ backup: PluginBackup, now: Date = Date()) throws -> URL? {
        let item = backupDirectory.appending(path: backup.id, directoryHint: .isDirectory)
        guard backup.id == item.lastPathComponent, backup.id.hasPrefix(PluginInstallLayout.backupPrefix),
              Self.previousBuilds.contains(backup.digest) || Self.fingerprint(ofPlugin: source) == backup.digest
        else { throw PluginInstallError.invalidBackup }
        return try replace(with: item, digest: backup.digest, now: now)
    }

    @discardableResult
    public func install(now: Date = Date()) throws -> URL? {
        guard bundledVersion != nil, let digest = Self.fingerprint(ofPlugin: source) else {
            throw PluginInstallError.bundledPluginUnreadable(source)
        }
        return try replace(with: source, digest: digest, now: now)
    }

    /// Stage and verify the complete replacement before touching the current copy.
    /// On APFS the exchange puts the original straight into its backup slot.
    private func replace(with item: URL, digest: String, now: Date) throws -> URL? {
        let manager = FileManager.default
        guard Self.fingerprint(ofPlugin: item) == digest else { throw PluginInstallError.invalidBackup }
        try manager.createDirectory(at: modulesDirectory, withIntermediateDirectories: true)
        let existing = isInstalled
        let staged = existing ? try backupSlot(now: now) :
            modulesDirectory.appending(path: ".Huefletch.installing-\(UUID().uuidString)", directoryHint: .isDirectory)
        try manager.copyItem(at: item, to: staged)
        do {
            Self.removeFinderMetadata(in: staged)
            guard Self.fingerprint(ofPlugin: staged) == digest else { throw PluginInstallError.invalidBackup }
            if !existing {
                try manager.moveItem(at: staged, to: destination)
                return nil
            }
            // Never fall back to removing the working plug-in if the volume
            // cannot perform an atomic exchange.
            guard renamex_np(staged.path, destination.path, UInt32(RENAME_SWAP)) == 0 else {
                let code = errno
                throw NSError(domain: NSPOSIXErrorDomain, code: Int(code))
            }
            return staged
        } catch {
            try? manager.removeItem(at: staged)
            throw error
        }
    }

    /// Moves the installed plug-in to the backup folder; returns where it went.
    @discardableResult
    public func remove(now: Date = Date()) throws -> URL? {
        try moveExistingToBackup(now: now)
    }

    private func moveExistingToBackup(now: Date) throws -> URL? {
        let manager = FileManager.default
        guard Self.exists(destination) else { return nil }
        let target = try backupSlot(now: now)
        try manager.moveItem(at: destination, to: target)
        return target
    }

    private func backupSlot(now: Date) throws -> URL {
        try FileManager.default.createDirectory(at: backupDirectory, withIntermediateDirectories: true)
        var target = backupDirectory.appending(path: PluginInstallLayout.backupName(for: now), directoryHint: .isDirectory)
        var suffix = 2
        while Self.exists(target) {
            target = backupDirectory.appending(path: PluginInstallLayout.backupName(for: now) + "-\(suffix)", directoryHint: .isDirectory)
            suffix += 1
        }
        return target
    }

    static func version(ofPlugin plugin: URL) -> SemanticVersion? {
        let info = plugin.appending(path: "Info.lua")
        guard (try? plugin.resourceValues(forKeys: [.isSymbolicLinkKey]).isSymbolicLink) == false,
              let values = try? info.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey]),
              values.isRegularFile == true, values.isSymbolicLink == false, (values.fileSize ?? .max) < 262144 else { return nil }
        guard let text = try? String(contentsOf: info, encoding: .utf8) else { return nil }
        return SemanticVersion.fromPluginInfo(text)
    }

    /// A digest of the plug-in's files (names and contents, Finder metadata
    /// ignored), to tell two builds with the same version apart.
    static func fingerprint(ofPlugin plugin: URL) -> String? {
        let manager = FileManager.default
        let keys: Set<URLResourceKey> = [.isDirectoryKey, .isSymbolicLinkKey, .isRegularFileKey, .fileSizeKey]
        var complete = true
        guard let root = try? plugin.resourceValues(forKeys: keys), root.isDirectory == true,
              root.isSymbolicLink == false,
              let enumerator = manager.enumerator(at: plugin, includingPropertiesForKeys: Array(keys),
                    errorHandler: { _, _ in complete = false; return false }) else { return nil }
        let base = plugin.resolvingSymlinksInPath().path + "/"
        var files: [(String, URL)] = []
        var remaining = 16 * 1024 * 1024
        for case let url as URL in enumerator {
            guard let entry = try? url.resourceValues(forKeys: keys), entry.isSymbolicLink == false else { return nil }
            if entry.isDirectory == true || url.lastPathComponent == ".DS_Store" { continue }
            let full = url.resolvingSymlinksInPath().path
            guard entry.isRegularFile == true, full.hasPrefix(base), files.count < 1024,
                  let size = entry.fileSize, size >= 0, size <= remaining else { return nil }
            remaining -= size
            files.append((String(full.dropFirst(base.count)), url))
        }
        guard complete, !files.isEmpty else { return nil }
        var hasher = SHA256()
        for (relative, url) in files.sorted(by: { $0.0 < $1.0 }) {
            guard let data = try? Data(contentsOf: url) else { return nil }
            hasher.update(data: Data("\(relative)\0\(data.count)\0".utf8))
            hasher.update(data: data)
        }
        return hasher.finalize().map { String(format: "%02x", $0) }.joined()
    }

    private static func removeFinderMetadata(in folder: URL) {
        let manager = FileManager.default
        guard let enumerator = manager.enumerator(at: folder, includingPropertiesForKeys: nil) else { return }
        for case let url as URL in enumerator where url.lastPathComponent == ".DS_Store" {
            try? manager.removeItem(at: url)
        }
    }
}

public enum PluginInstallError: Error, Equatable, LocalizedError, Sendable {
    case bundledPluginUnreadable(URL)
    case lightroomIsRunning
    case invalidBackup

    public var errorDescription: String? {
        switch self {
        case .bundledPluginUnreadable:
            "This copy of Huefletch does not contain a readable Lightroom plug-in. Download Huefletch again from GitHub."
        case .lightroomIsRunning:
            "Quit Lightroom Classic first: it keeps plug-in code in memory."
        case .invalidBackup:
            "The plug-in files changed or could not be verified. The installed copy was left in place."
        }
    }
}
