import Foundation

do {
    let args = Array(CommandLine.arguments.dropFirst())
    guard let command = args.first else { throw InstallError(message: "Missing command.") }
    switch command {
    case "install":
        guard args.count == 4 else { throw InstallError(message: "Expected install STAGED DESTINATION IDENTIFIER.") }
        try installBundle(
            staged: URL(fileURLWithPath: args[1], isDirectory: true),
            identity: AppIdentity(
                identifier: args[3], destination: URL(fileURLWithPath: args[2], isDirectory: true)
            )
        )
    case "plan":
        guard args.count == 3 else { throw InstallError(message: "Expected plan DESTINATION IDENTIFIER.") }
        let identity = AppIdentity(
            identifier: args[2], destination: URL(fileURLWithPath: args[1], isDirectory: true)
        )
        try validateDestination(identity)
        let snapshot = try DockPreferences().read()
        if let index = snapshot.persistent.firstIndex(where: identity.matches) {
            let count = snapshot.persistent.filter(identity.matches).count
            print("Dock plan: refresh slot \(index + 1), merging \(count) existing ChuQin item(s).")
        } else {
            print("Dock plan: add ChuQin to the end of pinned apps.")
        }
    case "validate":
        guard args.count == 3 else { throw InstallError(message: "Expected validate APP IDENTIFIER.") }
        try validateBundle(
            URL(fileURLWithPath: args[1], isDirectory: true),
            allowedIdentifiers: [args[2]]
        )
    default:
        throw InstallError(message: "Unknown command: \(command)")
    }
} catch {
    fputs("\(error.localizedDescription)\n", stderr)
    exit(1)
}
