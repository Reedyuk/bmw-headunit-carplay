import Foundation

// Fixture checks for the offline cache, session, history and outcome models. Arguments: repository root. No GUI or vehicle required.
@main enum OutcomesCheck {
    static func fails(_ body: () throws -> Void) -> Bool { do { try body(); return false } catch { return true } }

    static func main() throws {
        let root = URL(fileURLWithPath: CommandLine.arguments[1])
        let source = try FileManager.default.contentsOfDirectory(atPath: root.appendingPathComponent("src").path)
            .filter { $0.hasSuffix(".rs") }
            .map { try String(contentsOf: root.appendingPathComponent("src/\($0)"), encoding: .utf8) }
            .joined()

        // #20 offline packages
        for package in Offline.packages {
            precondition(source.contains(package.sha256), "Unknown sha for \(package.file)")
            precondition(source.contains(package.file) || package.file.hasSuffix("-0.1.3-armhf.tar"), "Unknown file \(package.file)")
        }
        precondition(Offline.packages.count == 8, "Windows prefetch set changed")
        precondition(Offline.summary(Offline.evaluate(found: [:])) == .empty)
        var found = Dictionary(uniqueKeysWithValues: Offline.packages.map { ($0.file, $0.sha256) })
        precondition(Offline.summary(Offline.evaluate(found: found)) == .complete)
        found[Offline.packages[0].file] = "deadbeef"
        precondition(Offline.evaluate(found: found)[0].1 == .invalid)
        found[Offline.packages[1].file] = nil
        precondition(Offline.summary(Offline.evaluate(found: found)) == .incomplete(verified: 6, total: 8))
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let emptyScan = try Offline.scan(folder: folder)
        precondition(Offline.summary(emptyScan) == .empty)
        try Data("not the release".utf8).write(to: folder.appendingPathComponent(Offline.packages[0].file))
        let scanned = try Offline.scan(folder: folder)
        precondition(scanned[0].1 == .invalid && Offline.summary(scanned) != .complete)

        // #24 restart
        var restart = RestartSession()
        restart.apply(.connectionClosed)
        precondition(restart.state == .idle)
        restart.apply(.requested)
        restart.apply(.reconnected)
        precondition(restart.state == .pending)
        restart.apply(.connectionClosed)
        precondition(restart.state == .disconnected, "A closed connection must not count as recovery")
        restart.apply(.reconnected)
        precondition(restart.state == .recovered)

        // #21 identity
        precondition(Authentication.compare(expected: "car-A", observed: "car-A") == .match)
        precondition(Authentication.compare(expected: "car-A", observed: "car-B") == .mismatch)
        precondition(Authentication.compare(expected: "car-A", observed: nil) == .unverified)
        let studio = try String(contentsOf: root.appendingPathComponent("macOS/Studio/Studio.swift"), encoding: .utf8)
        precondition(studio.contains("process.arguments = [action]"), "Engine arguments must stay fixed")

        // #26 remote handoff
        var handoff = RemoteHandoff()
        handoff.apply(.consent)
        precondition(handoff.state == .idle, "Consent needs an offer")
        handoff.apply(.offer); handoff.apply(.consent)
        precondition(handoff.state == .consented)
        handoff.apply(.revoke)
        precondition(handoff.state == .revoked)
        handoff.apply(.offer); handoff.apply(.consent); handoff.apply(.disconnect)
        precondition(handoff.state == .disconnected && !RemoteHandoff.liveSupport)
        precondition(!handoff.report.contains(where: \.isNumber))

        // #28 wireless
        let gui = try String(contentsOf: root.appendingPathComponent("src/gui.rs"), encoding: .utf8)
        for a in WirelessAdapter.supported {
            precondition(gui.contains("VID_\(a.vendor)") && gui.contains("PID_\(a.product)"), "Adapter not in Windows list: \(a.name)")
        }
        precondition(WirelessAdapter.classify([("2357", "012e")]) == .supported("TP-Link Archer T3U Nano"))
        precondition(WirelessAdapter.classify([]) == .absent)
        precondition(WirelessAdapter.classify([("2357", "0000")]) == .unknown)
        precondition(WirelessAdapter.classify(nil) == .unknown)

        // #31 #32 #37 #38
        precondition(Outcomes.controller(worksInCarPlay: true, controllerResponds: false) == .affected)
        precondition(Outcomes.controller(worksInCarPlay: true, controllerResponds: true) == .unaffected)
        precondition(Outcomes.controller(worksInCarPlay: nil, controllerResponds: true) == .inconclusive)
        precondition(Outcomes.controller(worksInCarPlay: false, controllerResponds: false) == .inconclusive)
        precondition(Outcomes.onlineServices(supported: true, repairApplied: true, restored: .present) == .verifiedRestore)
        precondition(Outcomes.onlineServices(supported: false, repairApplied: true, restored: .present) == .unsupported)
        precondition(Outcomes.onlineServices(supported: true, repairApplied: true, restored: .absent) == .pendingRepair)
        precondition(Outcomes.onlineServices(supported: true, repairApplied: false, restored: .present) == .verifiedRestore)
        precondition(Outcomes.onlineServices(supported: true, repairApplied: false, restored: .unavailable) == .uncertain)
        precondition(Outcomes.legacyWireless(legacy: .present, current: .absent) == .legacyOnly)
        precondition(Outcomes.legacyWireless(legacy: .absent, current: .present) == .currentOnly)
        precondition(Outcomes.legacyWireless(legacy: .present, current: .present) == .mixed)
        precondition(Outcomes.legacyWireless(legacy: .present, current: .unavailable) == .ambiguous)
        precondition(Outcomes.storeStatus(.unavailable) != Outcomes.storeStatus(.absent))

        // #39-#43 guards
        precondition(Radxa.health(reachable: false, bridgeRunning: nil) == .absent)
        precondition(Radxa.health(reachable: true, bridgeRunning: true) == .reachable)
        precondition(Radxa.health(reachable: true, bridgeRunning: false) == .unhealthy)
        precondition(Radxa.setup(finished: true, interrupted: false, answeredAfterRestart: false) == .setupComplete)
        precondition(Radxa.setup(finished: true, interrupted: false, answeredAfterRestart: true) == .ready)
        precondition(Radxa.setup(finished: true, interrupted: true, answeredAfterRestart: true) == .interrupted)
        let card = Radxa.Volume(id: "disk4", removable: true, isSystem: false)
        precondition(Radxa.mayTarget(card, typed: "disk4"))
        precondition(!Radxa.mayTarget(card, typed: "disk5"))
        precondition(!Radxa.mayTarget(.init(id: "disk0", removable: false, isSystem: true), typed: "disk0"))
        precondition(!Radxa.redacted("psk=hunter2").contains("hunter2") && !Radxa.redacted("SSID: HomeNet").contains("HomeNet"))
        precondition(Radxa.redacted("hostname=radxa") == "hostname=radxa")
        precondition(!Radxa.redacted("wpa_passphrase Net hunter2").contains("hunter2") && !Radxa.redacted("https://user:pw@host").contains("pw"))
        precondition(fails { _ = try Offline.scan(folder: folder.appendingPathComponent("missing")) }, "Unreadable folder must not read as empty")

        // #25 history and sleep
        let file = folder.appendingPathComponent("history/history.json")
        let history = JobHistory(url: file)
        precondition(history.load().isEmpty)
        try history.append(JobRecord(kind: .connectionCheck, outcome: .cancelled, date: Date(timeIntervalSince1970: 0)))
        precondition(JobHistory(url: file).load().count == 1, "History must survive a restart")
        for _ in 0..<60 { try history.append(JobRecord(kind: .connectionCheck, outcome: .timeout, date: Date())) }
        precondition(history.load().count == JobHistory.limit)
        let stored = try String(contentsOf: file, encoding: .utf8)
        precondition(!stored.contains("192.") && !stored.contains("en0") && !stored.contains("password"))
        try history.clear()
        precondition(history.load().isEmpty)
        let guardian = ActivityGuard()
        guardian.begin(); guardian.begin()
        precondition(guardian.isHeld)
        guardian.end(); guardian.end()
        precondition(!guardian.isHeld, "Activity assertion must be released")

        // #29 #30 #33 #34 #35 #36 scope labels
        precondition(Catalog.access.count == 5)
        precondition(Catalog.entries(for: .mgu).filter { $0.kind == .inCarStore }.count == 7)
        for e in Catalog.entries where e.kind == .inCarStore {
            precondition(e.availability.contains("In-car offering") && e.availability.contains("Never a Mac install"))
        }
        for id in ["app-nbt-mynbt", "app-nbt-off", "app-evo-id6", "app-mgu-store"] {
            precondition(Catalog.entries.first { $0.id == id }?.detail != nil, "Missing detail for \(id)")
        }
        precondition(Catalog.entries.first { $0.id == "app-evo-id6" }!.availability.contains("ID6 only"))
        print("outcomes ok")
    }
}
