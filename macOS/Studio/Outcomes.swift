import Foundation

/// Tri-state evidence. Unavailable means the check could not run; it is never the same as absent.
enum Probe: Equatable { case present, absent, unavailable }

/// Restart tracking (#24). The Mac sends no restart command; these states describe what a session can honestly report.
struct RestartSession: Equatable {
    enum Event { case requested, connectionClosed, reconnected }
    enum State: Equatable {
        case idle, pending, disconnected, recovered
        var label: String {
            switch self {
            case .idle: "No restart requested"
            case .pending: "Restart requested · waiting"
            case .disconnected: "Connection closed · not verified as a restart"
            case .recovered: "Reachable again · identity unverified"
            }
        }
    }

    private(set) var state = State.idle
    private var closed = false

    mutating func apply(_ event: Event) {
        switch (event, state) {
        case (.requested, _): state = .pending; closed = false
        case (.connectionClosed, .pending): state = .disconnected; closed = true
        case (.reconnected, .disconnected) where closed: state = .recovered
        default: break
        }
    }
}

/// Authentication modes (#21). Only the unauthenticated wired TCP check exists on the Mac.
enum Authentication {
    static let unsupported = ["Password entry", "Remembered credentials", "Key-based sessions", "Unit identity verification"]

    enum Identity: Equatable { case match, mismatch, unverified }

    static func compare(expected: String?, observed: String?) -> Identity {
        guard let expected, let observed, !expected.isEmpty, !observed.isEmpty else { return .unverified }
        return expected == observed ? .match : .mismatch
    }
}

/// Remote assistance (#26). The Windows companion is not supported; this only models a consent handoff.
struct RemoteHandoff: Equatable {
    enum Event { case offer, consent, revoke, disconnect }
    enum State: Equatable { case idle, offered, consented, revoked, disconnected }

    static let liveSupport = false
    private(set) var state = State.idle

    mutating func apply(_ event: Event) {
        switch (event, state) {
        case (.offer, .idle), (.offer, .revoked), (.offer, .disconnected): state = .offered
        case (.consent, .offered): state = .consented
        case (.revoke, .offered), (.revoke, .consented): state = .revoked
        case (.disconnect, .consented): state = .disconnected
        default: break
        }
    }

    /// Only fixed words leave the handoff: no identifiers, addresses or session text.
    var report: String { "Remote assistance · \(state) · no live session" }
}

/// Original NBT wireless compatibility (#28), from the adapter IDs the Windows app lists as working.
enum WirelessAdapter {
    static let supported: [(vendor: String, product: String, name: String)] = [
        ("2357", "011E", "TP-Link Archer T2U Nano"),
        ("2357", "012D", "TP-Link Archer T3U"),
        ("2357", "012E", "TP-Link Archer T3U Nano"),
        ("2C4E", "010A", "Mercusys MA30N"),
    ]
    static let prerequisites = "Needs a supported USB Wi-Fi stick in the car and SSH that works without the unlock stick. Wired CarPlay stays available."

    enum Result: Equatable { case supported(String), absent, unknown }

    /// `adapters` are vendor and product IDs read from a fixture or a USB listing. Only the listed IDs count as supported.
    static func classify(_ adapters: [(vendor: String, product: String)]?) -> Result {
        guard let adapters else { return .unknown }
        if adapters.isEmpty { return .absent }
        for a in adapters {
            if let hit = supported.first(where: { $0.vendor.caseInsensitiveCompare(a.vendor) == .orderedSame && $0.product.caseInsensitiveCompare(a.product) == .orderedSame }) {
                return .supported(hit.name)
            }
        }
        return .unknown
    }
}

/// Repair outcomes without device evidence (#31, #32, #37, #38).
enum Outcomes {
    enum Controller: Equatable { case affected, unaffected, inconclusive }

    /// Bench evidence is still required before a fix or its undo counts as verified.
    static func controller(worksInCarPlay: Bool?, controllerResponds: Bool?) -> Controller {
        guard let worksInCarPlay, let controllerResponds else { return .inconclusive }
        return worksInCarPlay && !controllerResponds ? .affected : .unaffected
    }

    enum OnlineServices: Equatable { case unsupported, pendingRepair, verifiedRestore, uncertain }

    static func onlineServices(supported: Bool, repairApplied: Bool, restored: Probe) -> OnlineServices {
        guard supported else { return .unsupported }
        if repairApplied { return .pendingRepair }
        switch restored {
        case .present: return .verifiedRestore
        case .absent, .unavailable: return .uncertain
        }
    }

    enum LegacyWireless: Equatable { case none, legacyOnly, currentOnly, mixed, ambiguous }

    static func legacyWireless(legacy: Probe, current: Probe) -> LegacyWireless {
        switch (legacy, current) {
        case (.unavailable, _), (_, .unavailable): .ambiguous
        case (.present, .present): .mixed
        case (.present, .absent): .legacyOnly
        case (.absent, .present): .currentOnly
        case (.absent, .absent): .none
        }
    }

    /// Cleanup may only touch the legacy add-on; the current bundle is never a removal target.
    static func cleanupRemovesCurrentBundle(_ state: LegacyWireless) -> Bool { false }

    static func storeStatus(_ probe: Probe) -> String {
        switch probe {
        case .present: "mgu Store present"
        case .absent: "mgu Store not installed"
        case .unavailable: "mgu Store status unavailable · not the same as missing"
        }
    }
}

/// Radxa and removable media (#39–#43). No write workflow exists on the Mac; these guards define the limits.
enum Radxa {
    enum Health: Equatable { case absent, reachable, unhealthy }

    static func health(reachable: Bool, bridgeRunning: Bool?) -> Health {
        guard reachable else { return .absent }
        return bridgeRunning == true ? .reachable : .unhealthy
    }

    enum Setup: Equatable { case notStarted, interrupted, setupComplete, ready }

    /// Setup completion is not readiness: the bridge must answer after the board restarts.
    static func setup(finished: Bool, interrupted: Bool, answeredAfterRestart: Bool) -> Setup {
        if interrupted { return .interrupted }
        if !finished { return .notStarted }
        return answeredAfterRestart ? .ready : .setupComplete
    }

    struct Volume { let id: String; let removable: Bool; let isSystem: Bool }

    /// The typed identifier must equal the selected volume. System and fixed volumes are always refused.
    static func mayTarget(_ volume: Volume, typed: String) -> Bool {
        volume.removable && !volume.isSystem && !volume.id.isEmpty && typed == volume.id
    }

    /// Removes assigned secrets from a configuration line before it reaches a log or report.
    static func redacted(_ line: String) -> String {
        let secretKeys = ["psk", "password", "passphrase", "key", "token", "ssid"]
        guard let split = line.firstIndex(where: { $0 == "=" || $0 == ":" }) else { return line }
        let key = line[..<split].trimmingCharacters(in: .whitespaces).lowercased()
        return secretKeys.contains { key.contains($0) } ? String(line[...split]) + " [redacted]" : line
    }
}
