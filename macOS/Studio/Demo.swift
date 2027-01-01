import Foundation

/// A scripted head unit for demonstrations. It holds state only: no network, no files, no processes.
struct DemoSession: Equatable {
    static let banner = "Simulated · no device is contacted and nothing is installed"
    static let unit = "Simulated NBT EVO ID5"
    static let steps = ["Confirm target", "Stage package", "Write files", "Verify files", "Restart unit"]

    enum Phase: Equatable {
        case disconnected, connected, ready
        case installing(step: Int)
        case interrupted(step: Int)
        case installed, removed
    }

    private(set) var phase = Phase.disconnected
    private(set) var log: [String] = []

    mutating func connect() {
        guard phase == .disconnected else { return }
        phase = .connected
        note("Connected to \(Self.unit)")
    }

    mutating func check() {
        guard phase == .connected || phase == .removed else { return }
        phase = .ready
        note("Check passed: unit supported, package not installed")
    }

    mutating func beginInstall() {
        guard phase == .ready else { return }
        phase = .installing(step: 0)
        note("\(Self.steps[0])…")
    }

    mutating func advance() {
        guard case .installing(let step) = phase else { return }
        note("\(Self.steps[step]) done")
        if step + 1 < Self.steps.count {
            phase = .installing(step: step + 1)
            note("\(Self.steps[step + 1])…")
        } else {
            phase = .installed
            note("Installed and verified. Restart reported separately")
        }
    }

    mutating func interrupt() {
        guard case .installing(let step) = phase else { return }
        phase = .interrupted(step: step)
        note("Connection lost during \"\(Self.steps[step])\". Result unknown")
    }

    /// A lost connection is never treated as success: recovery re-checks and starts from the beginning.
    mutating func recover() {
        guard case .interrupted = phase else { return }
        phase = .ready
        note("Reconnected and re-checked. Package state unverified, ready to retry")
    }

    mutating func remove() {
        guard phase == .installed else { return }
        phase = .removed
        note("Removed and verified. Package no longer present")
    }

    mutating func disconnect() {
        self = DemoSession()
    }

    private mutating func note(_ line: String) { log.append(line) }

    var status: String {
        switch phase {
        case .disconnected: "Not connected"
        case .connected: "Connected"
        case .ready: "Ready"
        case .installing(let step): "Installing · step \(step + 1) of \(Self.steps.count)"
        case .interrupted: "Interrupted"
        case .installed: "Installed and verified"
        case .removed: "Removed"
        }
    }

    var canConnect: Bool { phase == .disconnected }
    var canCheck: Bool { phase == .connected || phase == .removed }
    var canInstall: Bool { phase == .ready }
    var canInterrupt: Bool { if case .installing = phase { true } else { false } }
    var canRecover: Bool { if case .interrupted = phase { true } else { false } }
    var canRemove: Bool { phase == .installed }
    var canDisconnect: Bool { phase != .disconnected }
    var isInstalling: Bool { canInterrupt }
}
