import SwiftUI

struct DeviceView: View {
    @ObservedObject var link: WiredLink
    @ObservedObject var unit: UnitActions

    var body: some View {
        Form {
            Section {
                Text("Device").font(.largeTitle.bold())
                Text(unit.headline).accessibilityIdentifier("deviceHeadline")
                if let progress = unit.progress { ProgressView(value: progress) }
            }
            if unit.takesPassword {
                Section("Unit login") {
                    SecureField("Root password", text: $unit.password).accessibilityIdentifier("unitPassword")
                    Text("Sent only to the unit over SSH. Never saved.").font(.callout).foregroundStyle(.secondary)
                }
            }
            Section("Actions") {
                ForEach(unit.actions) { action in
                    VStack(alignment: .leading) {
                        Button(action.name) { unit.perform(action.name) }.disabled(!action.enabled)
                        Text(action.reason).font(.callout).foregroundStyle(.secondary)
                    }
                }
            }
            if !unit.log.isEmpty {
                Section("Activity") {
                    ForEach(Array(unit.log.enumerated()), id: \.offset) { Text($1) }
                }
            }
        }.formStyle(.grouped)
    }
}
