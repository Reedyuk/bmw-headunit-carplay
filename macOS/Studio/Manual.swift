import SwiftUI
import Network

@MainActor final class WiredLink: ObservableObject {
    @Published private(set) var adapters: [String] = []
    @Published var selection = ""
    @Published private(set) var status: LinkStatus = .disconnected
    @Published private(set) var active = false
    private let monitor = NWPathMonitor(requiredInterfaceType: .wiredEthernet)
    private var interfaces: [NWInterface] = []
    private var connection: NWConnection?
    private var timeout: Task<Void, Never>?
    private var denyFirst = true
    #if DEBUG
    let detectionFixture = CommandLine.arguments.contains("--simulate-detection")
    var simulated: Bool { detectionFixture || CommandLine.arguments.contains("--simulate-enet") }
    #else
    let simulated = false
    let detectionFixture = false
    #endif

    func start() {
        if detectionFixture { attachFixture() }
        guard !simulated else { return }
        monitor.pathUpdateHandler = { [weak self] path in
            let wired = path.availableInterfaces.filter { $0.type == .wiredEthernet }
            Task { @MainActor in
                guard let self else { return }
                self.interfaces = wired
                self.adapters = wired.map(\.name)
                if !self.adapters.contains(self.selection) {
                    self.stop()
                    self.selection = self.adapters.first ?? ""
                }
            }
        }
        monitor.start(queue: .main)
    }

    func attachFixture() {
        guard simulated else { return }
        selection = detectionFixture ? "en1" : "Test Ethernet"
        adapters = [selection]
    }

    func stop(_ reason: LinkStatus = .disconnected) {
        timeout?.cancel()
        connection?.cancel()
        connection = nil
        active = false
        status = reason
    }

    func close() {
        monitor.cancel()
        stop()
    }

    private func observeClosure(_ link: NWConnection) {
        link.receive(minimumIncompleteLength: 1, maximumLength: 4096) { [weak self, weak link] _, _, complete, error in
            Task { @MainActor in
                guard let self, let link, self.connection === link else { return }
                if complete || error != nil {
                    self.stop(.ended)
                } else {
                    self.observeClosure(link)
                }
            }
        }
    }

    private func handleFailure(_ error: NWError, denied: Bool) {
        if case .posix(let code) = error, code == .EPERM || code == .EACCES {
            stop(.denied)
        } else {
            stop(denied ? .denied : .unavailable)
        }
    }

    func connect(_ address: IPv4Address, port: NWEndpoint.Port) {
        guard !active else { return }
        if simulated {
            if denyFirst {
                denyFirst = false
                handleFailure(.posix(.EACCES), denied: false)
            } else {
                active = true
                status = .connected
            }
            return
        }
        guard let adapter = interfaces.first(where: { $0.name == selection }) else { return }
        let parameters = NWParameters.tcp
        parameters.requiredInterface = adapter
        let link = NWConnection(host: .ipv4(address), port: port, using: parameters)
        connection = link
        active = true
        status = .connecting
        link.stateUpdateHandler = { [weak self, weak link] state in
            Task { @MainActor in
                guard let self, let link, self.connection === link else { return }
                switch state {
                case .ready:
                    self.timeout?.cancel()
                    self.status = .connected
                    self.observeClosure(link)
                case .waiting(let error), .failed(let error):
                    self.handleFailure(error, denied: link.currentPath?.unsatisfiedReason == .localNetworkDenied)
                default: break
                }
            }
        }
        timeout = Task { [weak self, weak link] in
            try? await Task.sleep(for: .seconds(8))
            guard !Task.isCancelled, let link, self?.connection === link else { return }
            self?.stop(.timeout)
        }
        link.start(queue: .main)
    }
}

struct Manual: View {
    @Binding var manual: Bool
    @StateObject private var link = WiredLink()
    @State private var target = ""
    @State private var port = "6801"

    @State private var matches: [String] = []
    @State private var suggested = false
    @State private var refresh = 0
    @State private var hint = ""

    private func lookup() async {
        let adapter = link.selection
        guard !adapter.isEmpty, !link.active else { return }
        do {
            let results: [String]
            if link.simulated {
                let rows = link.detectionFixture && refresh == 0
                    ? "? (169.254.199.99) at 02:00:00:00:00:01 on en1 ifscope\n? (169.254.1.0) at 02:00:00:00:00:02 on en1 ifscope"
                    : "? (169.254.199.99) at (incomplete) on en1 ifscope\n? (169.254.1.0) at 02:00:00:00:00:02 on en2 ifscope"
                results = Suggestions.defaults.filter { Suggestions.matchesCache(rows, address: $0, adapter: adapter) }
            } else {
                results = try await Suggestions.cached(on: adapter)
            }
            guard !Task.isCancelled, link.selection == adapter, !link.active else { return }
            matches = results
            if suggested && !results.contains(target) {
                target = ""
                suggested = false
            }
            hint = results.isEmpty ? "No cached matches. Enter the address manually." :
                (results.count > 1 ? "Multiple possible units. Choose an address." : "Possible unit • Identity unverified")
        } catch {
            guard !Task.isCancelled else { return }
            matches = []
            if suggested { target = ""; suggested = false }
            hint = "Lookup unavailable. Enter the address manually."
        }
    }

    private var address: IPv4Address? {
        guard let ip = IPv4Address(target) else { return nil }
        let bytes = Array(ip.rawValue)
        guard bytes[0] == 10 || (bytes[0] == 172 && (16...31).contains(bytes[1]))
            || bytes.prefix(2).elementsEqual([192, 168])
            || bytes.prefix(2).elementsEqual([169, 254]) else { return nil }
        return ip
    }

    var body: some View {
        Form {
            Section {
                Text("Manual ENET").font(.largeTitle.bold())
                Text("Check one wired TCP endpoint. No commands are sent. A connection does not verify the head unit’s identity.")
                if link.simulated && link.adapters.isEmpty {
                    Button("Attach test adapter") { link.attachFixture() }
                }
            }
            Section("Connection") {
                if link.adapters.isEmpty {
                    Text("No wired adapter available")
                } else {
                    Picker("Ethernet adapter", selection: $link.selection) {
                        ForEach(link.adapters, id: \.self) { Text($0) }
                    }
                }
                if !link.selection.isEmpty && !link.active {
                    HStack {
                        Text(hint).foregroundStyle(.secondary)
                        Spacer()
                        Button("Refresh") { refresh += 1 }
                    }
                    if !matches.isEmpty {
                        HStack {
                            ForEach(matches, id: \.self) { match in
                                Button(match) { target = match; suggested = true }
                            }
                        }
                    }
                }
                TextField("Target IPv4", text: Binding(get: { target }, set: { target = $0; suggested = false }), prompt: Text("Private or link-local address"))
                    .accessibilityIdentifier("Target IPv4")
                TextField("TCP port", text: $port)
                if !target.isEmpty && address == nil {
                    Text("Enter a private or link-local IPv4 address.")
                }
            }.disabled(link.active)
            Section {
                LabeledContent("Status") { Text(link.status.rawValue) }
                HStack {
                    if link.active {
                        Button("Disconnect") { link.stop() }
                    } else {
                        Button("Connect") {
                            if let address, let number = UInt16(port), number > 0,
                               let endpoint = NWEndpoint.Port(rawValue: number) {
                                link.connect(address, port: endpoint)
                            }
                        }.disabled(address == nil || link.adapters.isEmpty || (UInt16(port) ?? 0) == 0)
                    }
                    Spacer()
                    ReportButton(report: .wired(link.status, adapters: link.adapters.count, simulated: link.simulated))
                    Button("Return to demo") {
                        link.close()
                        manual = false
                    }
                }
            }
        }
        .formStyle(.grouped)
        .frame(minWidth: 800, minHeight: 540)
        .onAppear { link.start() }
        .onChange(of: link.selection) {
            matches = []
            target = ""
            suggested = false
            hint = ""
        }
        .task(id: "\(link.selection)-\(refresh)-\(link.active)") {
            guard !link.selection.isEmpty, !link.active else { return }
            repeat {
                await lookup()
                do { try await Task.sleep(for: .seconds(15)) } catch { return }
            } while !Task.isCancelled
        }
        .onDisappear { link.close() }
    }
}
