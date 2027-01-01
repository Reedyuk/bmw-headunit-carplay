import Foundation

struct UnitAction: Identifiable, Equatable {
    let name: String
    let enabled: Bool
    let reason: String
    var id: String { name }
}

/// What the Device tab can do with the unit on the other end of the link.
/// The base class sends nothing; `RealUnit` is the engine-backed one.
@MainActor class UnitActions: ObservableObject {
    @Published var status: LinkStatus = .disconnected
    @Published var password = ""
    var takesPassword: Bool { false }
    var headline: String { DeviceActions.headline(for: status) }
    var progress: Double? { nil }
    var log: [String] { [] }
    var actions: [UnitAction] {
        DeviceActions.names.map { UnitAction(name: $0, enabled: false, reason: DeviceActions.reason(for: status)) }
    }

    func linkChanged(_ status: LinkStatus) { self.status = status }
    func perform(_ name: String) {}
    func shutdown() {}
}

/// A scripted unit that answers once the scripted link is connected.
@MainActor final class ScriptedUnit: UnitActions {
    private var session = DemoSession()
    private var ticker: Task<Void, Never>?

    override var headline: String {
        status == .connected || session.canRecover ? "\(DemoSession.unit) · \(session.status)" : super.headline
    }

    override var progress: Double? {
        if case .installing(let step) = session.phase { Double(step) / Double(DemoSession.steps.count) } else { nil }
    }

    override var log: [String] { session.log }

    override var actions: [UnitAction] {
        let linked = status == .connected
        let unavailable = "Not available · connect a unit first"
        return DeviceActions.names.map { name in
            switch name {
            case "Check readiness": UnitAction(name: name, enabled: linked && session.canCheck, reason: linked ? "Checks the unit without changing it" : unavailable)
            case "Install or update apps": UnitAction(name: name, enabled: linked && session.canInstall, reason: linked ? "Requires a passed check" : unavailable)
            case "Remove apps": UnitAction(name: name, enabled: linked && session.canRemove, reason: linked ? "Requires an installed package" : unavailable)
            default: UnitAction(name: name, enabled: false, reason: "Not available on Mac")
            }
        }
    }

    override func linkChanged(_ status: LinkStatus) {
        let was = self.status
        super.linkChanged(status)
        objectWillChange.send()
        if status == .connected {
            if session.canRecover { session.recover() } else { session.connect() }
        } else if was == .connected {
            ticker?.cancel()
            session.interrupt()
        }
    }

    override func perform(_ name: String) {
        switch name {
        case "Check readiness": session.check()
        case "Install or update apps": install()
        case "Remove apps": session.remove()
        default: break
        }
        objectWillChange.send()
    }

    override func shutdown() { ticker?.cancel() }

    private func install() {
        session.beginInstall()
        ticker = Task { [weak self] in
            while !Task.isCancelled, self?.session.isInstalling == true {
                try? await Task.sleep(for: .seconds(1.2))
                guard !Task.isCancelled, let self else { return }
                self.session.advance()
                self.objectWillChange.send()
            }
        }
    }
}
