import SwiftUI
import UniformTypeIdentifiers

struct DisksView: View {
    @ObservedObject var write: DiskWrite
    @ObservedObject var media: MediaList
    @State private var choosing = false

    var body: some View {
        Form {
            Section {
                Text("Disks").font(.largeTitle.bold())
                Text("Erases and writes one removable disk. Nothing else is touched, and only a disk you pick and confirm by typing its name.").foregroundStyle(.secondary)
            }
            Section("Disk") {
                Button("Look for removable media") { media.refresh() }.accessibilityIdentifier("refreshDisks")
                ForEach(media.disks) { disk in
                    Button { write.select(disk.id) } label: {
                        Label(disk.summary, systemImage: write.selected == disk.id ? "largecircle.fill.circle" : "circle")
                    }.buttonStyle(.plain).accessibilityAddTraits(write.selected == disk.id ? .isSelected : []).accessibilityIdentifier("pick-\(disk.id)")
                }
                if media.disks.isEmpty { Text("No removable disks found").foregroundStyle(.secondary) }
                TextField("Type the disk's name (for example disk4) to confirm", text: $write.confirm).accessibilityIdentifier("confirmDisk")
            }
            Section("Make a normal stick again") {
                Text("Erases the whole disk and formats it FAT32, for a stick that the head unit could not use.").font(.callout).foregroundStyle(.secondary)
                Button("Restore stick") { write.restore { await media.reload() } }.disabled(!write.confirmed).accessibilityIdentifier("restoreStick")
            }
            Section("Write a Radxa card") {
                Text("Writes the Radxa OS image and the home Wi-Fi to a microSD card, then reads everything back. Writing a disk needs administrator rights.").font(.callout).foregroundStyle(.secondary)
                HStack {
                    Button("Choose image…") { choosing = true }.accessibilityIdentifier("chooseImage")
                    Text(write.image?.lastPathComponent ?? "No image chosen").foregroundStyle(.secondary).accessibilityIdentifier("imageName")
                }
                TextField("Home Wi-Fi name", text: $write.ssid).accessibilityIdentifier("cardSsid")
                SecureField("Home Wi-Fi password", text: $write.password).accessibilityIdentifier("cardPassword")
                Button("Write Radxa card") { write.makeCard { await media.reload() } }.disabled(!write.canMakeCard).accessibilityIdentifier("writeCard")
                if write.writingCard { Button("Cancel writing") { write.cancel() }.accessibilityIdentifier("cancelWrite") }
            }
            Section { Text(write.message).accessibilityIdentifier("writeMessage") }
        }.formStyle(.grouped)
            .fileImporter(isPresented: $choosing, allowedContentTypes: [.data]) { result in
                if case .success(let url) = result { write.image = url }
            }
            .onAppear { media.refresh() }
    }
}
