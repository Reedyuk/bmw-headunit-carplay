import SwiftUI

struct RadxaView: View {
    @ObservedObject var radxa: RadxaCheck
    @ObservedObject var media: MediaList

    var body: some View {
        Form {
            Section {
                Text("Radxa").font(.largeTitle.bold())
                Text("Wireless CarPlay bridge board and its microSD card. These only read.").foregroundStyle(.secondary)
            }
            Section("Board") {
                TextField("Board address", text: $radxa.host).accessibilityIdentifier("radxaHost")
                SecureField("Board password (default rock)", text: $radxa.password).accessibilityIdentifier("radxaPassword")
                Button("Check Radxa") { radxa.checkBoard() }.accessibilityIdentifier("checkRadxa")
                Button("Check prepared card") { Task { await media.reload(); radxa.checkCard(volumes: media.disks.flatMap(\.volumes)) } }.accessibilityIdentifier("checkCard")
                ForEach(Array(radxa.lines.enumerated()), id: \.offset) { Text($1).accessibilityIdentifier("radxaLine\($0)") }
                Text("These only read. The app never changes the board or the card.").font(.callout).foregroundStyle(.secondary)
            }
        }.formStyle(.grouped)
    }
}
