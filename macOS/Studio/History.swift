import Foundation

/// Private local job history. Entries hold only fixed enums and a date: no addresses, adapters, names or secrets.
struct JobRecord: Codable, Equatable {
    enum Kind: String, Codable { case connectionCheck }
    enum Outcome: String, Codable { case ended, timeout, denied, unavailable, cancelled }
    let kind: Kind
    let outcome: Outcome
    let date: Date
}

struct JobHistory {
    static let limit = 50
    let url: URL

    static var standard: JobHistory {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return JobHistory(url: base.appendingPathComponent("BMW Headunit Studio/history.json"))
    }

    func load() -> [JobRecord] {
        guard let data = try? Data(contentsOf: url) else { return [] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return (try? decoder.decode([JobRecord].self, from: data)) ?? []
    }

    func append(_ record: JobRecord) throws {
        try save(Array((load() + [record]).suffix(Self.limit)))
    }

    func clear() throws {
        do { try FileManager.default.removeItem(at: url) }
        catch CocoaError.fileNoSuchFile {}
    }

    private func save(_ records: [JobRecord]) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        try encoder.encode(records).write(to: url, options: .atomic)
    }
}

/// Keeps the Mac awake only while a job is active. Ending twice is harmless.
final class ActivityGuard {
    private var token: NSObjectProtocol?
    var isHeld: Bool { token != nil }

    func begin() {
        guard token == nil else { return }
        token = ProcessInfo.processInfo.beginActivity(options: [.idleSystemSleepDisabled, .suddenTerminationDisabled], reason: "BMW Headunit Studio connection check")
    }

    func end() {
        guard let token else { return }
        ProcessInfo.processInfo.endActivity(token)
        self.token = nil
    }

    deinit { end() }
}
