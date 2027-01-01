import Foundation

struct DiskWriteError: Error { let message: String }

/// The only code that erases or writes a disk. Every call names one whole disk and repeats it as `confirm`; the engine
/// refuses anything else (internal disks, partitions, huge disks) before it changes anything.
protocol DiskWriter {
    /// A normal FAT32 stick again.
    func restore(disk: String, confirm: String) async throws -> String
    /// Radxa OS onto a card, with the home Wi-Fi in its first-boot file.
    /// Writing stops at the next block once a file appears at `cancel`.
    func makeCard(disk: String, confirm: String, image: URL, ssid: String, password: String, cancel: URL) async throws -> String
}

struct EngineDiskWriter: DiskWriter {
    private struct Envelope: Decodable {
        struct Done: Decodable { let restored, written: String? }
        let ok: Bool
        let result: Done?
        let error: String?
    }

    func restore(disk: String, confirm: String) async throws -> String {
        let done = try await call("media-restore", ["disk": disk, "confirm": confirm], elevated: false)
        return "Restored \(done.restored ?? disk) as a normal stick."
    }

    func makeCard(disk: String, confirm: String, image: URL, ssid: String, password: String, cancel: URL) async throws -> String {
        let body = ["disk": disk, "confirm": confirm, "image": image.path, "ssid": ssid, "password": password, "cancel": cancel.path]
        let done = try await call("radxa-make", body, elevated: true)
        return "Radxa card written and checked on \(done.written ?? disk). Eject it and put it in the board."
    }

    private func call(_ action: String, _ body: [String: String], elevated: Bool) async throws -> Envelope.Done {
        let json = String(decoding: try JSONSerialization.data(withJSONObject: body), as: UTF8.self)
        let envelope: Envelope = elevated
            ? try await Engine.runElevated(action, json: json)
            : try await Engine.run(action, adapter: json)
        guard envelope.ok, let result = envelope.result else { throw DiskWriteError(message: envelope.error ?? "No answer from the engine") }
        return result
    }
}

extension Engine {
    /// Runs the engine as administrator (raw disk writes need root). The request goes through a private temporary file
    /// that is deleted afterwards, never through the command line.
    static func runElevated<T: Decodable>(_ action: String, json: String) async throws -> T {
        try await Task.detached {
            guard let executable = Bundle.main.url(forAuxiliaryExecutable: "studio-check") else { throw CocoaError(.fileNoSuchFile) }
            let request = FileManager.default.temporaryDirectory.appendingPathComponent("studio-\(UUID().uuidString).json")
            guard FileManager.default.createFile(atPath: request.path, contents: Data(json.utf8), attributes: [.posixPermissions: 0o600]) else {
                throw CocoaError(.fileWriteUnknown)
            }
            defer { try? FileManager.default.removeItem(at: request) }
            let quoted = { (s: String) in "'" + s.replacingOccurrences(of: "'", with: "'\\''") + "'" }
            let shell = "\(quoted(executable.path)) \(action) < \(quoted(request.path)) 2>/dev/null"
            let script = "do shell script \"" + shell.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"") + "\" with administrator privileges"
            let process = Process()
            let output = Pipe()
            let errors = Pipe()
            process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
            process.arguments = ["-e", script]
            process.standardOutput = output
            process.standardError = errors
            try process.run()
            let data = output.fileHandleForReading.readDataToEndOfFile()
            let failure = String(decoding: errors.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            process.waitUntilExit()
            guard process.terminationStatus == 0 else {
                throw DiskWriteError(message: failure.contains("User canceled")
                    ? "Cancelled. Nothing was changed."
                    : "Administrator rights were not granted, or the system did not allow writing to the disk. Nothing was changed.")
            }
            return try JSONDecoder().decode(T.self, from: data)
        }.value
    }
}

/// Fixed answers for the scripted demo and UI tests. Never touches a disk.
struct ScriptedDiskWriter: DiskWriter {
    func restore(disk: String, confirm: String) async throws -> String { "Restored \(disk) as a normal stick." }

    func makeCard(disk: String, confirm: String, image: URL, ssid: String, password: String, cancel: URL) async throws -> String {
        for _ in 0..<20 {
            if FileManager.default.fileExists(atPath: cancel.path) {
                throw DiskWriteError(message: "Cancelled part-way. \(disk) holds an unfinished card and will not start. Write it again, or restore it as a stick.")
            }
            try await Task.sleep(nanoseconds: 100_000_000)
        }
        return "Radxa card written and checked on \(disk). Eject it and put it in the board."
    }
}

@MainActor final class DiskWrite: ObservableObject {
    @Published var selected = ""
    @Published var confirm = ""
    @Published var ssid = ""
    @Published var password = ""
    @Published var image: URL?
    @Published private(set) var busy = false
    @Published private(set) var writingCard = false
    private var cancelFile: URL?
    private var cancelRequested = false
    @Published private(set) var message = "Nothing written"
    private let writer: DiskWriter

    init(writer: DiskWriter) { self.writer = writer }

    /// Typing the disk's name again is the confirmation; an empty or different entry keeps the buttons off.
    var confirmed: Bool { !selected.isEmpty && confirm == selected && !busy }
    var canMakeCard: Bool { confirmed && image != nil && !ssid.isEmpty }

    func select(_ disk: String) { selected = disk; confirm = "" }

    func restore(then reload: @escaping () async -> Void) {
        guard confirmed else { message = "Type the disk's name to confirm first"; return }
        run("Restoring \(selected)…", reload) { [self] in try await writer.restore(disk: selected, confirm: confirm) }
    }

    func makeCard(then reload: @escaping () async -> Void) {
        guard canMakeCard, let image else { message = "Choose the image, enter the Wi-Fi name and confirm the disk first"; return }
        let cancel = FileManager.default.temporaryDirectory.appendingPathComponent("studio-cancel-\(UUID().uuidString)")
        cancelFile = cancel
        writingCard = true
        run("Writing \(selected)… this takes several minutes", reload) { [self] in
            try await writer.makeCard(disk: selected, confirm: confirm, image: image, ssid: ssid, password: password, cancel: cancel)
        }
    }

    /// Asks the engine to stop at the next block. The card is then reported as unfinished.
    func cancel() {
        guard writingCard, let cancelFile else { return }
        FileManager.default.createFile(atPath: cancelFile.path, contents: nil)
        cancelRequested = true
        message = "Cancelling… if the image is still being written the card is left unfinished"
    }

    private func run(_ start: String, _ reload: @escaping () async -> Void, _ work: @escaping () async throws -> String) {
        busy = true
        message = start
        Task {
            do {
                let done = try await work()
                // the engine looks for a cancel only while the image is being written; the check phase runs to the end
                message = cancelRequested ? "Cancel came too late, so the write finished. " + done : done
            }
            catch let error as DiskWriteError { message = error.message }
            catch { message = "The write failed. Take the disk out, put it in again and check it before using it." }
            confirm = ""
            if let cancelFile { try? FileManager.default.removeItem(at: cancelFile) }
            cancelFile = nil
            cancelRequested = false
            writingCard = false
            busy = false
            await reload()
        }
    }
}
