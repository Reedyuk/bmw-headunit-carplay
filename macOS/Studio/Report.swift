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

struct Report: Identifiable {
    enum Source {
        case mac, imported

        var heading: String {
            switch self {
            case .mac: return "This Mac • ENET snapshot\nNo head-unit data collected"
            case .imported: return "Imported log • historical evidence\nNo live head-unit data collected"
            }
        }
        var filename: String { self == .mac ? "Mac ENET Report.txt" : "Imported Log Report.txt" }
        var action: String { self == .mac ? "Preview Mac report" : "Preview imported report" }
    }

    let source: Source
    private let lines: [String]

    static func mac(adapters: Int, status: LinkStatus, readings: [String]) -> Report {
        Report(source: .mac, lines: ["Wired adapters: \(adapters)", status.rawValue, "Unit identity unverified"] + readings)
    }

    static func imported(_ findings: [String]) -> Report? {
        findings.isEmpty ? nil : Report(source: .imported, lines: findings)
    }

    func save(to url: URL) throws {
        try text.write(to: url, atomically: true, encoding: .utf8)
    }

    var id: String { text }
    var text: String { (["BMW Headunit Studio", source.heading, ""] + lines).joined(separator: "\n") }
}

struct ReportButton: View {
    let report: Report
    @State private var snapshot: Report?

    var body: some View {
        Button(report.source.action) { snapshot = report }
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
            ScrollView {
                Text(report.text)
                .font(.body.monospaced()).textSelection(.enabled)
                .accessibilityIdentifier("reportBody").accessibilityValue(report.text)
                .padding().frame(maxWidth: .infinity, alignment: .leading)
                .background(.quaternary, in: RoundedRectangle(cornerRadius: 10))
            }.frame(maxHeight: 340)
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
        panel.nameFieldStringValue = report.source.filename
        saving = true
        outcome = ""
        panel.begin { response in
            defer { saving = false }
            guard response == .OK, let url = panel.url else {
                outcome = "Save cancelled"
                return
            }
            do {
                try report.save(to: url)
                outcome = "Report saved"
            } catch {
                outcome = "Save failed. Try another location."
            }
        }
    }
}
