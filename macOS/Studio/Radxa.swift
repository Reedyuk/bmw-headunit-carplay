import Foundation

struct BoardReport: Decodable, Equatable {
    struct Service: Decodable, Equatable { let name: String; let active: Bool }
    let host, model, bluetoothName: String
    let services: [Service]
    let setUp, healthy: Bool
    let ssid: String?
    let todo: [String]
    /// what the board's own setup log says: notStarted, unfinished, completed or "failed <code>"
    let setup: String

    var setupLine: String? {
        switch setup {
        case "completed": return "Setup finished on the board"
        case "unfinished": return "Setup started but the board has not finished (or lost power). Check again in a minute."
        case "notStarted": return nil
        default: return "Setup failed on the board (\(setup)). Set it up again."
        }
    }

    var lines: [String] {
        var values = ["\(model) at \(host)", setUp ? "Car Wi-Fi \(ssid ?? "set")" : "Bridge not set up yet"]
        if let setupLine { values.append(setupLine) }
        values += services.map { "\($0.name): \($0.active ? "running" : "not running")" }
        values += healthy ? ["\(setup == "completed" ? "Ready after restart" : "Healthy"). Pair the iPhone with \"\(bluetoothName)\" once."] : todo.map { "To do: \($0)" }
        return values
    }
}

struct SetupStart: Decodable, Equatable {
    /// "confirmed": the board said it began finishing. "unconfirmed": the connection ended first.
    let started: String
    let log: [String]

    var lines: [String] {
        let head = started == "confirmed"
            ? "Setup started. The board finishes by itself and restarts as the car Wi-Fi in about a minute. It is not ready yet: check it again after that."
            : "The connection ended as the board began finishing. Check the board again in a minute to see whether setup ran."
        return [head] + log.filter { !$0.isEmpty }
    }
}

struct CardReport: Decodable, Equatable {
    let state: String
    let ssid: String?
    let passwordSet: Bool?
    let problems: [String]

    var lines: [String] {
        switch state {
        case "ready": return ["Ready: first boot joins \"\(ssid ?? "")\"" + (passwordSet == true ? " with a password." : ".")]
        case "blank": return ["Radxa card not configured yet. The Windows tool's Configure card does that; this app does not write cards."]
        case "missing": return problems
        default: return problems.isEmpty ? ["The card cannot be used as it is."] : problems
        }
    }
}

/// Reads a Radxa bridge board and a prepared card (read-only), and sets a board up once the user confirmed.
protocol RadxaSource {
    func board(host: String, password: String) async throws -> BoardReport
    func card(beforeText: String?) async throws -> CardReport
    /// Installs the bridge on the board and starts its own finish job. The only write here: the caller confirms first.
    func setUp(host: String, password: String) async throws -> SetupStart
}

struct EngineRadxa: RadxaSource {
    private struct Envelope: Decodable { let ok: Bool; let result: BoardReport?; let error: String? }

    func board(host: String, password: String) async throws -> BoardReport {
        let body = try JSONSerialization.data(withJSONObject: ["host": host, "password": password])
        let envelope: Envelope = try await Engine.run("radxa", adapter: String(decoding: body, as: UTF8.self))
        guard envelope.ok, let result = envelope.result else { throw RadxaError(message: envelope.error ?? "No answer from the board") }
        return result
    }

    private struct SetupEnvelope: Decodable { let ok: Bool; let result: SetupStart?; let error: String? }

    func setUp(host: String, password: String) async throws -> SetupStart {
        let body = try JSONSerialization.data(withJSONObject: ["host": host, "password": password])
        let envelope: SetupEnvelope = try await Engine.run("radxa-setup", adapter: String(decoding: body, as: UTF8.self))
        guard envelope.ok, let result = envelope.result else { throw RadxaError(message: envelope.error ?? "No answer from the board") }
        return result
    }

    func card(beforeText: String?) async throws -> CardReport {
        let text: Any = beforeText ?? NSNull()
        let body = try JSONSerialization.data(withJSONObject: ["text": text])
        return try await Engine.run("radxa-card", adapter: String(decoding: body, as: UTF8.self))
    }
}

struct RadxaError: Error { let message: String }

/// Fixed answers for the scripted demo and UI tests.
struct ScriptedRadxa: RadxaSource {
    func board(host: String, password: String) async throws -> BoardReport {
        BoardReport(host: host, model: "Radxa ZERO 3W", bluetoothName: "BMW NBT",
                    services: ["nbt-gadget", "nbt-bridge", "bluetooth", "avahi-daemon", "NetworkManager"].map { .init(name: $0, active: true) },
                    setUp: true, healthy: true, ssid: "NBT-CarPlay", todo: [], setup: "completed")
    }

    func setUp(host: String, password: String) async throws -> SetupStart {
        SetupStart(started: "confirmed", log: ["Board: Linux aarch64 Radxa ZERO 3W", "  copy nbt-setup.sh"])
    }

    func card(beforeText: String?) async throws -> CardReport {
        CardReport(state: "ready", ssid: "Home", passwordSet: true, problems: [])
    }
}

@MainActor final class RadxaCheck: ObservableObject {
    @Published var host = ""
    @Published var password = ""
    @Published var confirmSetup = false
    @Published private(set) var lines: [String] = ["Not checked yet"]
    @Published private(set) var setupLines: [String] = ["Not started"]
    private let source: RadxaSource

    init(source: RadxaSource) { self.source = source }

    func checkBoard() {
        let address = host.trimmingCharacters(in: .whitespaces)
        guard !address.isEmpty else { lines = ["Enter the board's address first"]; return }
        lines = ["Reading the board…"]
        let secret = password.isEmpty ? "rock" : password
        Task {
            do { lines = try await source.board(host: address, password: secret).lines }
            catch let error as RadxaError { lines = [error.message] }
            catch { lines = ["Could not read the board"] }
        }
    }

    func setUpBoard() {
        let address = host.trimmingCharacters(in: .whitespaces)
        guard !address.isEmpty else { setupLines = ["Enter the board's address first"]; return }
        guard confirmSetup else { setupLines = ["Tick the box first: setup installs software on the board and restarts it"]; return }
        setupLines = ["Setting up the board… (a few minutes)"]
        confirmSetup = false
        let secret = password.isEmpty ? "rock" : password
        Task {
            do { setupLines = try await source.setUp(host: address, password: secret).lines }
            catch let error as RadxaError { setupLines = [error.message] }
            catch { setupLines = ["Could not set up the board"] }
        }
    }

    /// Looks for the first-boot file on the mounted volumes of the listed disks.
    func checkCard(volumes: [Volume]) {
        lines = ["Reading the card…"]
        Task {
            var text: String?
            for mount in volumes.map(\.mount) where !mount.isEmpty {
                if let found = try? String(contentsOfFile: mount + "/before.txt", encoding: .utf8) { text = found; break }
            }
            do { lines = try await source.card(beforeText: text).lines }
            catch { lines = ["Could not check the card"] }
        }
    }
}
