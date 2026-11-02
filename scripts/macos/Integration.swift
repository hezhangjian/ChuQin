import AppKit
import CoreFoundation
import Darwin
import Foundation

typealias DockTile = [String: Any]

struct InstallError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

struct AppIdentity {
    let identifier: String
    let destination: URL

    var identifiers: Set<String> { [identifier, identifier + ".launcher"] }

    func matches(_ tile: DockTile) -> Bool {
        guard let data = tile["tile-data"] as? [String: Any] else { return false }
        if let id = data["bundle-identifier"] as? String, identifiers.contains(id) {
            return true
        }
        guard let file = data["file-data"] as? [String: Any],
              let path = file["_CFURLString"] as? String else { return false }
        let url: URL
        if path.hasPrefix("/") {
            url = URL(fileURLWithPath: path)
        } else if let parsed = URL(string: path), parsed.isFileURL {
            url = parsed
        } else {
            return false
        }
        if url.standardizedFileURL == destination.standardizedFileURL { return true }
        return Bundle(url: url)?.bundleIdentifier.map(identifiers.contains) ?? false
    }
}

func makeDockTile(_ identity: AppIdentity) throws -> DockTile {
    let bookmark = try identity.destination.bookmarkData(
        options: .suitableForBookmarkFile,
        includingResourceValuesForKeys: nil,
        relativeTo: nil
    )
    return [
        "GUID": Int.random(in: 1_000_000_000...Int(UInt32.max)),
        "tile-data": [
            "book": bookmark,
            "bundle-identifier": identity.identifier,
            "dock-extra": false,
            "file-data": [
                "_CFURLString": identity.destination.absoluteString,
                "_CFURLStringType": 15,
            ],
            "file-label": "ChuQin",
            "file-type": 41,
        ],
        "tile-type": "file-tile",
    ]
}

func replacingDockTiles(
    _ tiles: [DockTile], identity: AppIdentity, replacement: DockTile
) -> [DockTile] {
    var result: [DockTile] = []
    var inserted = false
    for tile in tiles {
        if identity.matches(tile) {
            if !inserted {
                result.append(replacement)
                inserted = true
            }
        } else {
            result.append(tile)
        }
    }
    if !inserted { result.append(replacement) }
    return result
}

struct DockSnapshot {
    let persistent: [DockTile]
    let recent: [DockTile]?
}

struct DockPreferences {
    private let domain = "com.apple.dock" as CFString
    private let persistentKey = "persistent-apps" as CFString
    private let recentKey = "recent-apps" as CFString

    func read() throws -> DockSnapshot {
        guard !CFPreferencesAppValueIsForced(persistentKey, domain),
              !CFPreferencesAppValueIsForced(recentKey, domain) else {
            throw InstallError(message: "Dock items are managed by a system policy.")
        }
        guard CFPreferencesAppSynchronize(domain),
              let persistent = CFPreferencesCopyAppValue(persistentKey, domain) as? [DockTile] else {
            throw InstallError(message: "Cannot read Dock preferences. Run in your logged-in macOS session.")
        }
        let recentValue = CFPreferencesCopyAppValue(recentKey, domain)
        if let recentValue, !(recentValue is [DockTile]) {
            throw InstallError(message: "Unexpected recent-apps format; Dock was not changed.")
        }
        return DockSnapshot(persistent: persistent, recent: recentValue as? [DockTile])
    }

    func write(_ snapshot: DockSnapshot) throws {
        CFPreferencesSetAppValue(persistentKey, snapshot.persistent as CFArray, domain)
        if let recent = snapshot.recent {
            CFPreferencesSetAppValue(recentKey, recent as CFArray, domain)
        }
        guard CFPreferencesAppSynchronize(domain) else {
            throw InstallError(message: "Could not save Dock preferences.")
        }
    }
}

func itemExists(_ url: URL) throws -> Bool {
    do {
        _ = try FileManager.default.attributesOfItem(atPath: url.path)
        return true
    } catch let error as NSError where error.domain == NSCocoaErrorDomain
        && (error.code == NSFileNoSuchFileError || error.code == NSFileReadNoSuchFileError) {
        return false
    }
}

func validateBundle(_ url: URL, identifier: String) throws {
    let attributes = try FileManager.default.attributesOfItem(atPath: url.path)
    guard attributes[.type] as? FileAttributeType == .typeDirectory else {
        throw InstallError(message: "Expected a real app directory, not a symlink: \(url.path)")
    }
    let plistURL = url.appendingPathComponent("Contents/Info.plist")
    let plist = try PropertyListSerialization.propertyList(
        from: Data(contentsOf: plistURL), format: nil
    ) as? [String: Any]
    guard plist?["CFBundleIdentifier"] as? String == identifier,
          plist?["CFBundlePackageType"] as? String == "APPL",
          let executable = plist?["CFBundleExecutable"] as? String,
          !executable.isEmpty,
          executable == (executable as NSString).lastPathComponent,
          FileManager.default.isExecutableFile(
              atPath: url.appendingPathComponent("Contents/MacOS/\(executable)").path
          ) else {
        throw InstallError(message: "Not a valid \(identifier) application: \(url.path)")
    }
}

func validateDestination(_ identity: AppIdentity) throws {
    if try itemExists(identity.destination) {
        try validateBundle(identity.destination, identifier: identity.identifier)
    }
}

func quitRunningApps(_ identity: AppIdentity) throws {
    let apps = NSWorkspace.shared.runningApplications.filter {
        $0.bundleIdentifier.map(identity.identifiers.contains) ?? false
    }
    for app in apps {
        print("Quitting \(app.localizedName ?? "ChuQin")...")
        guard app.terminate() else {
            throw InstallError(message: "Please quit ChuQin, then retry pnpm macos:install --skip-build.")
        }
    }
    let deadline = Date().addingTimeInterval(15)
    while apps.contains(where: { !$0.isTerminated }), Date() < deadline {
        RunLoop.current.run(until: Date().addingTimeInterval(0.1))
    }
    guard apps.allSatisfy(\.isTerminated) else {
        throw InstallError(message: "ChuQin is still running. Quit it and retry pnpm macos:install --skip-build.")
    }
}

func swapBundles(_ first: URL, _ second: URL) throws {
    let status = first.withUnsafeFileSystemRepresentation { firstPath in
        second.withUnsafeFileSystemRepresentation { secondPath in
            renamex_np(firstPath!, secondPath!, UInt32(RENAME_SWAP))
        }
    }
    guard status == 0 else {
        throw InstallError(message: "Cannot exchange app bundles: \(String(cString: strerror(errno))).")
    }
}

// The old app stays in staging until integration succeeds, so failures can roll back.
func replaceBundle(staged: URL, destination: URL, integrate: () throws -> Void) throws {
    let hadPrevious = try itemExists(destination)
    if hadPrevious {
        try swapBundles(staged, destination)
    } else {
        try FileManager.default.moveItem(at: staged, to: destination)
    }
    do {
        try integrate()
    } catch {
        let integrationError = error
        do {
            if hadPrevious {
                try swapBundles(staged, destination)
            } else {
                try FileManager.default.moveItem(at: destination, to: staged)
            }
        } catch {
            // Exit 2 tells the caller to retain staging, which may contain the previous app.
            fputs("Rollback failed. Preserve recovery files at \(staged.deletingLastPathComponent().path).\n", stderr)
            exit(2)
        }
        throw integrationError
    }
}

func installBundle(staged: URL, identity: AppIdentity) throws {
    try validateBundle(staged, identifier: identity.identifier)
    try validateDestination(identity)
    let preferences = DockPreferences()
    _ = try preferences.read()
    try FileManager.default.createDirectory(
        at: identity.destination.deletingLastPathComponent(),
        withIntermediateDirectories: true
    )
    let stagedDevice = try FileManager.default.attributesOfItem(atPath: staged.path)[.systemNumber] as? NSNumber
    let installedDevice = try FileManager.default.attributesOfItem(
        atPath: identity.destination.deletingLastPathComponent().path
    )[.systemNumber] as? NSNumber
    guard stagedDevice == installedDevice else {
        throw InstallError(message: "TMPDIR and ~/Applications must be on the same filesystem for an atomic install.")
    }
    try quitRunningApps(identity)
    let before = try preferences.read()
    try replaceBundle(staged: staged, destination: identity.destination) {
        do {
            let replacement = try makeDockTile(identity)
            try preferences.write(DockSnapshot(
                persistent: replacingDockTiles(before.persistent, identity: identity, replacement: replacement),
                recent: before.recent.map { $0.filter { !identity.matches($0) } }
            ))
        } catch {
            try preferences.write(before)
            throw error
        }
    }

    let restart = Process()
    restart.executableURL = URL(fileURLWithPath: "/usr/bin/killall")
    restart.arguments = ["-u", NSUserName(), "Dock"]
    try restart.run()
    restart.waitUntilExit()
    guard restart.terminationStatus == 0 else {
        throw InstallError(message: "Installed and saved Dock items, but could not restart Dock.")
    }
    print("Dock updated: one ChuQin entry, with a fresh bookmark.")
}
