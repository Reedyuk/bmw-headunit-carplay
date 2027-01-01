import Foundation
import Network

enum TransportEvent { case ready, closed, failed(denied: Bool) }

@MainActor protocol LinkHandle: AnyObject { func cancel() }

/// The only place the app touches the network. The real transport wraps Network.framework;
/// a scripted one stands in when no unit is available.
@MainActor protocol LinkTransport: AnyObject {
    func watchAdapters(_ update: @escaping @MainActor ([String]) -> Void)
    func stopWatching()
    func suggestions(on adapter: String) async throws -> [String]
    func open(adapter: String, address: IPv4Address, port: NWEndpoint.Port,
              events: @escaping @MainActor (TransportEvent) -> Void) -> LinkHandle?
}

@MainActor final class WiredTransport: LinkTransport {
    private let monitor = NWPathMonitor(requiredInterfaceType: .wiredEthernet)
    private var interfaces: [NWInterface] = []

    private final class Handle: LinkHandle {
        let connection: NWConnection
        init(_ connection: NWConnection) { self.connection = connection }
        func cancel() { connection.cancel() }
    }

    func watchAdapters(_ update: @escaping @MainActor ([String]) -> Void) {
        monitor.pathUpdateHandler = { [weak self] path in
            let wired = path.availableInterfaces.filter { $0.type == .wiredEthernet }
            Task { @MainActor in
                self?.interfaces = wired
                update(wired.map(\.name))
            }
        }
        monitor.start(queue: .main)
    }

    func stopWatching() { monitor.cancel() }

    func suggestions(on adapter: String) async throws -> [String] {
        try await Suggestions.cached(on: adapter)
    }

    func open(adapter: String, address: IPv4Address, port: NWEndpoint.Port,
              events: @escaping @MainActor (TransportEvent) -> Void) -> LinkHandle? {
        guard let interface = interfaces.first(where: { $0.name == adapter }) else { return nil }
        let parameters = NWParameters.tcp
        parameters.requiredInterface = interface
        let link = NWConnection(host: .ipv4(address), port: port, using: parameters)
        link.stateUpdateHandler = { [weak link] state in
            Task { @MainActor in
                switch state {
                case .ready:
                    events(.ready)
                    if let link { Self.observeClosure(link, events) }
                case .waiting(let error), .failed(let error):
                    var denied = link?.currentPath?.unsatisfiedReason == .localNetworkDenied
                    if case .posix(let code) = error, code == .EPERM || code == .EACCES { denied = true }
                    events(.failed(denied: denied))
                default: break
                }
            }
        }
        link.start(queue: .main)
        return Handle(link)
    }

    private static func observeClosure(_ link: NWConnection, _ events: @escaping @MainActor (TransportEvent) -> Void) {
        link.receive(minimumIncompleteLength: 1, maximumLength: 4096) { [weak link] _, _, complete, error in
            Task { @MainActor in
                guard let link else { return }
                if complete || error != nil { events(.closed) } else { observeClosure(link, events) }
            }
        }
    }
}

/// A scripted adapter and unit for demonstrations. It behaves like a wired link to the first
/// documented default address and refuses every other address, as a real cable would.
@MainActor final class ScriptedTransport: LinkTransport {
    static let adapter = "en-sim"

    private final class Handle: LinkHandle {
        var task: Task<Void, Never>?
        func cancel() { task?.cancel() }
    }

    func watchAdapters(_ update: @escaping @MainActor ([String]) -> Void) { update([Self.adapter]) }
    func stopWatching() {}

    func suggestions(on adapter: String) async throws -> [String] {
        adapter == Self.adapter ? [Suggestions.defaults[0]] : []
    }

    func open(adapter: String, address: IPv4Address, port: NWEndpoint.Port,
              events: @escaping @MainActor (TransportEvent) -> Void) -> LinkHandle? {
        let handle = Handle()
        let reachable = adapter == Self.adapter && "\(address)" == Suggestions.defaults[0]
        handle.task = Task { @MainActor in
            try? await Task.sleep(for: .seconds(reachable ? 0.8 : 2))
            guard !Task.isCancelled else { return }
            events(reachable ? .ready : .failed(denied: false))
        }
        return handle
    }
}
