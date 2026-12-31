import SwiftUI

private enum CICWorkflow: String, CaseIterable {
    case install = "Install CarPlay"
    case update = "Update CarPlay"
    case remove = "Remove CarPlay"
    case classic = "Android Auto 1.1.2"
    case newest = "Android Auto 1.1.3"

    var description: String {
        switch self {
        case .install: "First installation on a simulated CIC without CarPlay."
        case .update: "Update an existing simulated CarPlay installation."
        case .remove: "Remove CarPlay from the simulated CIC. Android Auto is unaffected."
        case .classic, .newest: "Android Auto uses separate media. Rollback uses an external uninstaller."
        }
    }

    var success: String {
        switch self {
        case .install: "CarPlay installed"
        case .update: "CarPlay updated"
        case .remove: "CarPlay removed"
        case .classic, .newest: rawValue + " installed"
        }
    }
}

private enum CICReport: String {
    case success = "Success"
    case unsupported = "Unsupported software"
    case missing = "Missing report"
    case incomplete = "Incomplete operation"

    case absent = "Nothing to remove"
    case partial = "Partial removal"

    static func options(for workflow: CICWorkflow) -> [Self] {
        workflow == .remove ? [.success, .absent, .partial, .missing] : [.success, .unsupported, .missing, .incomplete]
    }

    func outcome(for workflow: CICWorkflow) -> String {
        switch self {
        case .absent: "CarPlay was already absent"
        case .partial: "CarPlay was not fully removed"
        case .success: workflow.success
        case .unsupported: "Unsupported CIC software"
        case .missing: "No report found • Outcome unknown"
        case .incomplete: "Operation incomplete • Outcome unknown"
        }
    }
}

struct CICDemo: View {
    @Environment(\.dismiss) private var dismiss
    @State private var workflow = CICWorkflow.install
    @State private var report = CICReport.success
    @State private var prepared: CICWorkflow?
    @State private var result: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Label("CIC · iDrive 3", systemImage: "externaldrive").font(.title.bold())
            Text("Demo only. Each workflow starts with its own example vehicle. No USB drive is accessed.")
                .foregroundStyle(.secondary)
            Picker("Workflow", selection: $workflow) {
                ForEach(CICWorkflow.allCases, id: \.self) { Text($0.rawValue).tag($0) }
            }
            .accessibilityIdentifier("Workflow")
            .onChange(of: workflow) {
                prepared = nil
                result = nil
                report = .success
            }
            Text(workflow.description)
            Button("Prepare simulated media") {
                prepared = workflow
                result = nil
            }
            Divider()
            Picker("Simulated report", selection: $report) {
                ForEach(CICReport.options(for: workflow), id: \.self) { Text($0.rawValue).tag($0) }
            }
            .accessibilityIdentifier("Simulated report")
            .disabled(prepared == nil)
            .onChange(of: report) { result = nil }
            Text(result ?? (prepared == nil ? "No media prepared" : "Media ready • Result pending"))
                .font(.headline)
            HStack {
                Button("Read result") {
                    guard let prepared, prepared == workflow else { return }
                    result = report.outcome(for: prepared)
                }
                .disabled(prepared == nil)
                .buttonStyle(.borderedProminent)
                Spacer()
                Button("Done") { dismiss() }.keyboardShortcut(.cancelAction)
            }
        }
        .pickerStyle(.menu)
        .padding(26)
        .frame(width: 540)
        .fixedSize(horizontal: false, vertical: true)
    }
}
