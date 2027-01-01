import SwiftUI
import Network

@MainActor final class WiredLink: ObservableObject {
    @Published private(set) var adapters: [String] = []
    @Published var selection = ""
    @Published private(set) var status: LinkStatus = .disconnected
    var active: Bool { status == .connecting || status == .connected }
    private(set) var address: IPv4Address?
    private(set) var port: NWEndpoint.Port?
    private let transport: LinkTransport
    private var handle: LinkHandle?
    private var attempt = UUID()
    private var timeout: Task<Void, Never>?
    private let history = JobHistory.standard
    private let activity = ActivityGuard()
    @Published private(set) var records: [JobRecord] = JobHistory.standard.load()

    init(transport: LinkTransport? = nil) { self.transport = transport ?? WiredTransport() }

    func suggestions(on adapter: String) async throws -> [String] {
        try await transport.suggestions(on: adapter)
    }

    func start() {
        transport.watchAdapters { [weak self] names in
            guard let self else { return }
            self.adapters = names
            if !names.contains(self.selection) {
                self.stop()
                self.selection = names.first ?? ""
            }
        }
    }

    private func record(_ reason: LinkStatus) {
        let outcome: JobRecord.Outcome
        switch reason {
        case .ended: outcome = .ended
        case .timeout: outcome = .timeout
        case .denied: outcome = .denied
        case .unavailable: outcome = .unavailable
        default: outcome = .cancelled
        }
        try? history.append(JobRecord(kind: .connectionCheck, outcome: outcome, date: Date()))
        records = history.load()
    }

    func clearHistory() {
        do { try history.clear() } catch { return }
        records = []
    }

    func stop(_ reason: LinkStatus = .disconnected) {
        if handle != nil { record(reason) }
        activity.end()
        timeout?.cancel()
        handle?.cancel()
        handle = nil
        status = reason
    }

    func close() {
        transport.stopWatching()
        stop()
    }

    func connect(_ address: IPv4Address, port: NWEndpoint.Port) {
        guard !active, adapters.contains(selection) else { return }
        activity.begin()
        self.address = address
        self.port = port
        let id = UUID()
        attempt = id
        status = .connecting
        handle = transport.open(adapter: selection, address: address, port: port) { [weak self] event in
            guard let self, self.attempt == id, self.handle != nil else { return }
            switch event {
            case .ready:
                self.timeout?.cancel()
                self.activity.end()
                self.status = .connected
            case .closed: self.stop(.ended)
            case .failed(let denied): self.stop(denied ? .denied : .unavailable)
            }
        }
        if handle == nil { stop(.unavailable); return }
        timeout = Task { [weak self] in
            try? await Task.sleep(for: .seconds(8))
            guard !Task.isCancelled, let self, self.attempt == id, self.handle != nil else { return }
            self.stop(.timeout)
        }
    }
}
