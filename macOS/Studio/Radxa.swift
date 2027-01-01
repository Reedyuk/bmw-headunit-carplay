import Foundation

struct BoardReport: Decodable, Equatable {
    struct Service: Decodable, Equatable { let name: String; let active: Bool }
    let host, model, bluetoothName: String
    let services: [Service]
    let setUp, healthy: Bool
    let ssid: String?
    let todo: [String]

    var lines: [String] {
        var values = ["\(model) at \(host)", setUp ? "Car Wi-Fi \(ssid ?? "set")" : "Bridge not set up yet"]
        values += services.map { "\($0.name): \($0.active ? "running" : "not running")" }
        values += healthy ? ["Healthy. Pair the iPhone with \"\(bluetoothName)\" once."] : todo.map { "To do: \($0)" }
        return values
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

/// Reads a Radxa bridge board and a prepared card. Read-only: nothing here writes to the board or the card.
protocol RadxaSource {
    func board(host: String, password: String) async throws -> BoardReport
    func card(beforeText: String?) async throws -> CardReport
}

struct EngineRadxa: RadxaSource {
    private struct Envelope: Decodable { let ok: Bool; let result: BoardReport?; let error: String? }

    func board(host: String, password: String) async throws -> BoardReport {
        let body = try JSONSerialization.data(withJSONObject: ["host": host, "password": password])
        let envelope: Envelope = try await Engine.run("radxa", adapter: String(decoding: body, as: UTF8.self))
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
                    setUp: true, healthy: true, ssid: "NBT-CarPlay", todo: [])
    }

    func card(beforeText: String?) async throws -> CardReport {
        CardReport(state: "ready", ssid: "Home", passwordSet: true, problems: [])
    }
}

@MainActor final class RadxaCheck: ObservableObject {
    @Published var host = ""
    @Published var password = ""
    @Published private(set) var lines: [String] = ["Not checked yet"]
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
