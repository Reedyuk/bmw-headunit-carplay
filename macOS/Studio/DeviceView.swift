import SwiftUI

struct DeviceView: View {
    @ObservedObject var link: WiredLink

    var body: some View {
        Form {
            Section {
                Text("Device").font(.largeTitle.bold())
                Text(DeviceActions.headline(for: link.status)).accessibilityIdentifier("deviceHeadline")
            }
            Section("Actions") {
                ForEach(DeviceActions.names, id: \.self) { name in
                    VStack(alignment: .leading) {
                        Button(name) {}.disabled(true)
                        Text(DeviceActions.reason(for: link.status)).font(.callout).foregroundStyle(.secondary)
                    }
                }
            }
            Section {
                Text("To see these actions working against a simulated unit, use the Demo tab.")
                    .foregroundStyle(.secondary)
            }
        }.formStyle(.grouped)
    }
}
