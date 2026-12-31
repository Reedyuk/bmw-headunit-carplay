import Foundation

enum DemoTarget: String, CaseIterable {
    case first = "NBT A", second = "NBT B", evo = "NBT EVO"

    case id4 = "EVO ID4", id5 = "EVO ID5", id6 = "EVO ID6"

    case entry = "EntryNav2"

    var expected: DemoCheck.Result {
        switch self {
        case .first, .second: .nbt
        case .evo: .unsupported
        case .id4: .id4
        case .id5: .id5
        case .id6: .id6
        case .entry: .entrynav2
        }
    }

    var fixture: String { self == .evo ? "demo-evo" : "demo-" + expected.rawValue }

    var catalog: [DemoPackage] {
        switch self {
        case .first, .second: [.original]
        case .evo: []
        case .entry: [.android, .carPlay, .boost, .shift, .codes]
        case .id4: [.id4]
        case .id5, .id6: [.advanced, .android, .hud]
        }
    }
}

enum DemoPackage: String {
    case original = "CarPlay + Android Auto"
    case id4 = "NBT Evo ID4"
    case advanced = "CarPlay Advanced Settings"
    case android = "Android Auto"
    case hud = "HUD Plus"
    case carPlay = "Apple CarPlay"
    case boost = "BoostDeck"
    case shift = "ShiftDeck"
    case codes = "Engine Fault Codes"
}

struct DemoInventory {
    private var units: [DemoTarget: Set<DemoPackage>] = [.second: [.original], .id6: [.advanced]]
    var id5CarPlay = false
    var blockedEntryPackage: DemoPackage?

    func installed(on unit: DemoTarget) -> Set<DemoPackage> { units[unit] ?? [] }

    func restriction(_ package: DemoPackage, on unit: DemoTarget) -> String? {
        guard unit.catalog.contains(package) else { return "Unsupported for this generation" }
        let current = installed(on: unit)
        if current.contains(package) { return nil }
        if unit == .entry && package == blockedEntryPackage { return "Compatibility check failed" }
        if package == .hud && unit != .id6 { return "Requires factory HUD" }
        if (unit == .id5 || unit == .id6) && (package == .advanced || package == .android) {
            if unit == .id5 && !id5CarPlay { return "Requires working CarPlay" }
            let other: DemoPackage = package == .advanced ? .android : .advanced
            if current.contains(other) { return "Remove " + other.rawValue + " first" }
        }
        return nil
    }

    mutating func apply(_ package: DemoPackage, on unit: DemoTarget, installing: Bool) {
        guard restriction(package, on: unit) == nil else { return }
        if installing { units[unit, default: []].insert(package) }
        else { units[unit]?.remove(package) }
    }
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
    enum Result: String { case nbt, id4, id5, id6, entrynav2, unsupported }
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
            case let value where identified && result == nil && value.hasPrefix("result:"):
                guard let parsed = Result(rawValue: String(value.dropFirst(7))) else {
                    throw Failure.invalidResponse
                }
                result = parsed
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
