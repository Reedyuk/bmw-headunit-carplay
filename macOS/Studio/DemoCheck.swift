import Foundation

enum DemoCheck {
    enum Failure: Error { case invalidResponse }

    static func run(_ fixture: String, progress: @MainActor () -> Void) async throws {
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
        var complete = false
        for try await line in output.fileHandleForReading.bytes.lines {
            switch line {
            case "progress:identify" where !identified:
                identified = true
                await progress()
            case "result:nbt" where identified && !complete:
                complete = true
            default:
                throw Failure.invalidResponse
            }
        }
        process.waitUntilExit()
        guard complete, process.terminationStatus == 0 else {
            throw Failure.invalidResponse
        }
    }
}
