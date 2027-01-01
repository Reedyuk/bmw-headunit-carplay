import SwiftUI
import Network

struct Manual: View {
    @State private var readings: [String] = []
    @ObservedObject var link: WiredLink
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
            let results = try await link.suggestions(on: adapter)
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
                Text("Read-only diagnostics").font(.largeTitle.bold())
                Text("Check one wired TCP endpoint. No commands are sent. A connection does not verify the head unit’s identity.")
            }
            Diagnostics(adapter: link.selection, readings: $readings)
            Section("Manual ENET") {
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
                                Button(match) { target = match; suggested = true }.accessibilityLabel("Use suggested address \(match)")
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
            Section("Recent checks · stored on this Mac, no addresses or names") {
                if link.records.isEmpty { Text("No checks yet").foregroundStyle(.secondary) }
                ForEach(Array(link.records.suffix(5).reversed().enumerated()), id: \.offset) { _, record in
                    Text("\(record.date.formatted(date: .abbreviated, time: .shortened)) · \(record.outcome.rawValue)")
                }
                if !link.records.isEmpty { Button("Clear history") { link.clearHistory() } }
            }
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
                    ReportButton(report: .mac(adapters: link.adapters.count, status: link.status, readings: readings))
                }
            }
        }
        .formStyle(.grouped)
        .frame(minWidth: 800, minHeight: 700)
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
    }
}
