import AppKit
import Foundation

/// The real unit: the engine runs the Windows installer's own unit-side code over SSH (src/evo_ops.rs).
/// Every operation that changes the unit is confirmed first. Unverified on hardware.
@MainActor final class RealUnit: UnitActions {
    private let endpoint: () -> (host: String, port: Int)?
    private var busy = false
    private var lines: [String] = []
    private var identified = false

    init(endpoint: @escaping () -> (host: String, port: Int)?) { self.endpoint = endpoint }

    override var takesPassword: Bool { true }
    override var log: [String] { lines }
    override var headline: String {
        guard status == .connected else { return super.headline }
        return identified ? "NBT EVO head unit identified over SSH." : "TCP connection open. Click Identify unit to confirm what it is."
    }

    override var actions: [UnitAction] {
        let linked = status == .connected && endpoint() != nil
        let ready = linked && !busy && !password.isEmpty
        let why = !linked ? "Not available · connect a unit first" : busy ? "Working…" : password.isEmpty ? "Enter the unit's root password first" : ""
        return DeviceActions.names.map { name in
            switch name {
            case "Check readiness": UnitAction(name: name, enabled: ready, reason: ready ? "Reads the unit; changes nothing" : why)
            case "Install or update apps": UnitAction(name: name, enabled: ready, reason: ready ? "Writes to the unit after a backup and your confirmation" : why)
            case "Remove apps": UnitAction(name: name, enabled: ready, reason: ready ? "Removes CarPlay Advanced Settings after your confirmation" : why)
            case "Restart unit": UnitAction(name: name, enabled: ready, reason: ready ? "Restarts the unit's head unit software" : why)
            default: UnitAction(name: name, enabled: false, reason: "Not available on Mac yet")
            }
        }
    }

    override func linkChanged(_ status: LinkStatus) {
        super.linkChanged(status)
        if status != .connected { identified = false }
        objectWillChange.send()
    }

    override func perform(_ name: String) {
        guard let target = endpoint(), !busy else { return }
        let operation: String
        switch name {
        case "Check readiness": operation = "check"
        case "Install or update apps": operation = "install"
        case "Remove apps": operation = "uninstall"
        case "Restart unit": operation = "restart"
        default: return
        }
        var request: [String: Any] = ["host": target.host, "port": target.port, "user": "root", "password": password, "operation": operation]
        if operation != "identify" {
            guard let package = choose(file: true, message: "Choose the official nbtevo-carplay-advanced release zip (v1.5.3)") else { return }
            request["package"] = package.path
        }
        if operation == "install" {
            guard let folder = choose(file: false, message: "Choose a folder for the backup of the unit's files") else { return }
            request["backupDir"] = folder.path
        }
        guard confirm(operation, target.host) else { return }
        request["restart"] = operation == "install" || operation == "uninstall"
        lines = ["Starting \(name.lowercased()) on \(target.host)…"]
        busy = true
        objectWillChange.send()
        Task {
            let result = await Self.run(request) { [weak self] line in
                Task { @MainActor in self?.lines.append(line); self?.objectWillChange.send() }
            }
            busy = false
            if result.ok { identified = true }
            lines.append(result.ok ? "Done." : "Failed: \(result.message)")
            objectWillChange.send()
        }
    }

    private func choose(file: Bool, message: String) -> URL? {
        let panel = NSOpenPanel()
        panel.message = message
        panel.canChooseFiles = file
        panel.canChooseDirectories = !file
        panel.canCreateDirectories = !file
        return panel.runModal() == .OK ? panel.url : nil
    }

    private func confirm(_ operation: String, _ host: String) -> Bool {
        guard operation != "check" else { return true }
        let alert = NSAlert()
        alert.messageText = "Change the head unit at \(host)?"
        alert.informativeText = "This sends commands as root that change files on the car's head unit, and may restart it. "
            + "It uses the Windows installer's own logic but has not been verified on hardware from the Mac. Continue only if you accept the risk."
        alert.addButton(withTitle: "Cancel")
        alert.addButton(withTitle: operation.capitalized)
        return alert.runModal() == .alertSecondButtonReturn
    }

    private nonisolated static func run(_ request: [String: Any], progress: @escaping @Sendable (String) -> Void) async -> (ok: Bool, message: String) {
        await Task.detached {
            guard let executable = Bundle.main.url(forAuxiliaryExecutable: "studio-check"),
                  let body = try? JSONSerialization.data(withJSONObject: request) else { return (false, "engine not found") }
            let process = Process()
            let input = Pipe(), output = Pipe()
            process.executableURL = executable
            process.arguments = ["unit"]
            process.standardInput = input
            process.standardOutput = output
            process.standardError = FileHandle.nullDevice
            do { try process.run() } catch { return (false, error.localizedDescription) }
            try? input.fileHandleForWriting.write(contentsOf: body)
            try? input.fileHandleForWriting.close()
            var final: [String: Any]?
            do {
                for try await line in output.fileHandleForReading.bytes.lines {
                    if line.hasPrefix("RESULT "), let data = line.dropFirst(7).data(using: .utf8) {
                        final = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
                    } else {
                        progress(line)
                    }
                }
            } catch {}
            process.waitUntilExit()
            if final?["ok"] as? Bool == true { return (true, "") }
            return (false, final?["error"] as? String ?? "the engine stopped (exit \(process.terminationStatus))")
        }.value
    }
}
