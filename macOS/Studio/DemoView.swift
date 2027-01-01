import SwiftUI

struct DemoView: View {
    @State private var session = DemoSession()
    @State private var ticker: Task<Void, Never>?

    var body: some View {
        Form {
            Section {
                Text("Demo").font(.largeTitle.bold())
                Text(DemoSession.banner)
                    .font(.headline)
                    .padding(8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(.orange.opacity(0.25), in: RoundedRectangle(cornerRadius: 6))
                    .accessibilityIdentifier("demoBanner")
                Text("Walk through connect, check, install, interruption, recovery and removal against a scripted unit. Nothing here is real head-unit data.")
            }
            Section(DemoSession.unit) {
                Text(session.status).font(.title3).accessibilityIdentifier("demoStatus")
                if session.isInstalling, case .installing(let step) = session.phase {
                    ProgressView(value: Double(step), total: Double(DemoSession.steps.count))
                }
                HStack {
                    Button("Connect") { session.connect() }.disabled(!session.canConnect)
                    Button("Check") { session.check() }.disabled(!session.canCheck)
                    Button("Install package") { install() }.disabled(!session.canInstall)
                    Button("Simulate disconnect") { stop(); session.interrupt() }.disabled(!session.canInterrupt)
                    Button("Recover") { session.recover() }.disabled(!session.canRecover)
                    Button("Remove package") { session.remove() }.disabled(!session.canRemove)
                    Button("Reset") { stop(); session.disconnect() }.disabled(!session.canDisconnect)
                }
            }
            Section("Activity") {
                if session.log.isEmpty {
                    Text("No activity yet").foregroundStyle(.secondary)
                }
                ForEach(Array(session.log.enumerated()), id: \.offset) { Text($1) }
            }
        }
        .formStyle(.grouped)
        .onDisappear { stop(); session.disconnect() }
    }

    private func install() {
        session.beginInstall()
        ticker = Task {
            while !Task.isCancelled, session.isInstalling {
                try? await Task.sleep(for: .seconds(1.2))
                if !Task.isCancelled { session.advance() }
            }
        }
    }

    private func stop() { ticker?.cancel(); ticker = nil }
}
