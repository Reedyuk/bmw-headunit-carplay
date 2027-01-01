import SwiftUI

struct RadxaView: View {
    @ObservedObject var radxa: RadxaCheck
    @ObservedObject var media: MediaList

    var body: some View {
        Form {
            Section {
                Text("Radxa").font(.largeTitle.bold())
                Text("Wireless CarPlay bridge board and its microSD card. Checks only read; setting up changes the board.").foregroundStyle(.secondary)
            }
            Section("Board") {
                TextField("Board address", text: $radxa.host).accessibilityIdentifier("radxaHost")
                SecureField("Board password (default rock)", text: $radxa.password).accessibilityIdentifier("radxaPassword")
                Button("Check Radxa") { radxa.checkBoard() }.accessibilityIdentifier("checkRadxa")
                Button("Check prepared card") { Task { await media.reload(); radxa.checkCard(volumes: media.disks.flatMap(\.volumes)) } }.accessibilityIdentifier("checkCard")
            }
            Section("Set up the bridge") {
                Text("Installs the bridge on a board running Radxa OS, then the board finishes by itself and restarts. \"Started\" is not \"ready\": use Check Radxa after the restart.").font(.callout).foregroundStyle(.secondary)
                Toggle("Yes, set up the board at the address above", isOn: $radxa.confirmSetup).accessibilityIdentifier("confirmSetup")
                Button("Set up Radxa") { radxa.setUpBoard() }.accessibilityIdentifier("setUpRadxa")
                ForEach(Array(radxa.setupLines.enumerated()), id: \.offset) { Text($1).accessibilityIdentifier("setupLine\($0)") }
            }
            Section("Board and card result") {
                ForEach(Array(radxa.lines.enumerated()), id: \.offset) { Text($1).accessibilityIdentifier("radxaLine\($0)") }
                Text("Checks only read. The app never changes the board or the card unless you set it up below.").font(.callout).foregroundStyle(.secondary)
            }
        }.formStyle(.grouped)
    }
}
