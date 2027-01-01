import Foundation

struct Volume: Decodable, Equatable {
    let id, name, filesystem, mount: String
    let bytes: UInt64
}

struct Disk: Decodable, Equatable, Identifiable {
    let id, warning: String
    let bytes: UInt64
    let volumes: [Volume]

    var summary: String { "\(id) · \(ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)) · \(warning)" }
}

/// Lists attached removable disks. Read-only: nothing here erases, formats or writes to a disk.
protocol MediaSource {
    func disks() async throws -> [Disk]
}

struct DiskutilMedia: MediaSource {
    private struct Result: Decodable { let disks: [Disk] }

    func disks() async throws -> [Disk] {
        let xml = try await Task.detached { () -> String in
            let process = Process()
            let output = Pipe()
            process.executableURL = URL(fileURLWithPath: "/usr/sbin/diskutil")
            process.arguments = ["list", "-plist", "external", "physical"]
            process.standardOutput = output
            process.standardError = FileHandle.nullDevice
            try process.run()
            let data = output.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()
            guard process.terminationStatus == 0 else { throw CocoaError(.fileReadUnknown) }
            return String(decoding: data, as: UTF8.self)
        }.value
        let result: Result = try await Engine.run("media", adapter: xml)
        return result.disks
    }
}

/// Fixed answers for the scripted demo and UI tests.
struct ScriptedMedia: MediaSource {
    func disks() async throws -> [Disk] {
        [Disk(id: "disk4", warning: "Holds /Volumes/DEMO STICK", bytes: 15_931_539_456,
              volumes: [Volume(id: "disk4s1", name: "DEMO STICK", filesystem: "DOS_FAT_32", mount: "/Volumes/DEMO STICK", bytes: 15_931_000_000)])]
    }
}

@MainActor final class MediaList: ObservableObject {
    @Published private(set) var disks: [Disk] = []
    @Published private(set) var message = "Not checked yet"
    private let source: MediaSource

    init(source: MediaSource) { self.source = source }

    func refresh() {
        message = "Looking for removable media…"
        Task {
            do {
                disks = try await source.disks()
                message = disks.isEmpty ? "No removable media attached" : "\(disks.count) removable disk(s). This app only lists them and never writes to one."
            } catch {
                disks = []
                message = "Could not read the disk list"
            }
        }
    }
}
