import SwiftUI
import UniformTypeIdentifiers

// Only fixed status values and counts can enter an exported snapshot.
enum LinkStatus: String {
    case disconnected = "Disconnected"
    case connecting = "Connecting…"
    case connected = "TCP connected"
    case ended = "Connection ended"
    case denied = "Access denied"
    case unavailable = "Connection unavailable • Check the cable and address"
    case timeout = "Connection timed out"
}

enum Report: Identifiable {
    case wired(LinkStatus, adapters: Int, simulated: Bool)
    case demo(target: DemoTarget, connected: Bool, check: CheckState, interrupted: Bool, verifiedInstallation: Set<DemoPackage>?)

    var id: String { text }

    var text: String {
        var lines = ["BMW Headunit Studio", "Local diagnostic report", ""]
        switch self {
        case let .wired(status, count, simulated):
            lines.append(simulated ? "Mode: Simulated ENET" : "Mode: Manual ENET")
            lines.append("Wired adapters: \(count)")
            lines.append("Connection: \(status.rawValue)")
            lines.append("Head unit: Unverified")
        case let .demo(target, connected, check, interrupted, installed):
            lines.append("Mode: Demo • Simulated \(target.rawValue)")
            lines.append(connected ? "Connection: Connected" : "Connection: Disconnected")
            lines.append("Check: \(check.rawValue)")
            if interrupted { lines.append("Last operation: Outcome unknown") }
            if let installed {
                for package in target.catalog {
                    lines.append(package.rawValue + (installed.contains(package) ? ": Installed" : ": Absent"))
                }
            }
        }
        return lines.joined(separator: "\n")
    }
}

struct ReportButton: View {
    let report: Report
    @State private var snapshot: Report?

    var body: some View {
        Button("Preview report") { snapshot = report }
            .sheet(item: $snapshot) { ReportPreview(report: $0) }
    }
}

private struct ReportPreview: View {
    let report: Report
    @Environment(\.dismiss) private var dismiss
    @State private var outcome = ""
    @State private var saving = false

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("Report preview").font(.title.bold())
            Text("Addresses, identifiers, credentials and raw logs are excluded.")
            Text(report.text)
                .font(.body.monospaced()).textSelection(.enabled)
                .accessibilityIdentifier("reportBody").accessibilityValue(report.text)
                .padding().frame(maxWidth: .infinity, alignment: .leading)
                .background(.quaternary, in: RoundedRectangle(cornerRadius: 10))
            HStack {
                Text(outcome)
                Spacer()
                Button("Done") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Export report…", action: save).buttonStyle(.borderedProminent)
            }.disabled(saving)
        }.padding(24).frame(width: 520).interactiveDismissDisabled(saving)
    }

    private func save() {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.plainText]
        panel.nameFieldStringValue = "Headunit Report.txt"
        saving = true
        outcome = ""
        panel.begin { response in
            defer { saving = false }
            guard response == .OK, let url = panel.url else {
                outcome = "Save cancelled"
                return
            }
            do {
                try report.text.write(to: url, atomically: true, encoding: .utf8)
                outcome = "Report saved"
            } catch {
                outcome = "Save failed. Try another location."
            }
        }
    }
}
