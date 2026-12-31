import Foundation

enum DemoTarget: String, CaseIterable {
    case first = "NBT A", second = "NBT B", evo = "NBT EVO"

    var fixture: String { self == .evo ? "demo-evo" : "demo-nbt" }
}

enum CheckState: String {
    case idle, running, passed, unsupported, failed
    case installing, removing, verifying, installed, removed, unverified
    case retained = "Removal failed • Package still installed"

    var busy: Bool {
        self == .running || self == .installing || self == .removing || self == .verifying
    }

    var verified: Bool {
        self == .passed || self == .installed || self == .removed
    }
}

enum DemoCheck {
    enum Result { case nbt, unsupported }
    enum Failure: Error { case invalidResponse }

    static func run(_ fixture: String, progress: @MainActor () -> Void) async throws -> Result {
        guard let url = Bundle.main.url(forAuxiliaryExecutable: "studio-check") else {
            throw Failure.invalidResponse
        }
        let process = Process()
        let output = Pipe()
        process.executableURL = url
        process.arguments = [fixture == "demo-nbt" && CommandLine.arguments.contains("--slow-check") ? "demo-slow" : fixture]
        process.standardOutput = output
        try process.run()
        defer { if process.isRunning { process.terminate() } }

        var identified = false
        var result: Result?
        for try await line in output.fileHandleForReading.bytes.lines {
            switch line {
            case "progress:identify" where !identified:
                identified = true
                await progress()
            case "result:nbt" where identified && result == nil:
                result = .nbt
            case "result:unsupported" where identified && result == nil:
                result = .unsupported
            default:
                throw Failure.invalidResponse
            }
        }
        process.waitUntilExit()
        guard let result, process.terminationStatus == 0 else {
            throw Failure.invalidResponse
        }
        return result
    }
}
