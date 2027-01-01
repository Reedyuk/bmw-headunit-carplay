import SwiftUI

struct CatalogView: View {
    var body: some View {
        Form {
            Section {
                Text("Unit catalog").font(.largeTitle.bold())
                Text("The supported families and tools from the Windows app. The Mac app only offers read-only diagnostics, so every action here is unavailable.")
            }
            AccessView()
            ForEach(Catalog.Unit.allCases, id: \.self) { unit in
                Section(unit.rawValue) {
                    ForEach(Catalog.entries(for: unit)) { entry in
                        VStack(alignment: .leading) {
                            Text(entry.name)
                            Text(entry.availability).font(.callout).foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }.formStyle(.grouped)
    }
}

struct AccessView: View {
    var body: some View {
        Section("Access prerequisites") {
            ForEach(Catalog.access) { item in
                VStack(alignment: .leading) {
                    Text("\(item.name) · \(item.family)")
                    Text("Needs: \(item.prerequisite)").font(.callout)
                    Text(item.availability).font(.callout).foregroundStyle(.secondary)
                }
            }
        }
    }
}

struct AboutView: View {
    var body: some View {
        Form {
            Section {
                Text("BMW Headunit Studio").font(.largeTitle.bold())
                LabeledContent("Mac version") { Text(About.version()) }
                LabeledContent("Windows catalog") { Text("NBT CarPlay \(Catalog.windowsVersion)") }
                LabeledContent("Made by") { Link(About.maker, destination: About.makerURL) }
                Text(About.licence)
                Text("Updates are not available in this build.").foregroundStyle(.secondary)
            }
            Section("Fixes and tools by \(About.maker)") {
                Text(About.makerTools)
                Text("These Windows tools are not available on the Mac.").foregroundStyle(.secondary)
            }
            Section("Credits: what runs in the car is their work") {
                Text("This app installs nothing. Give these projects a star on GitHub.").foregroundStyle(.secondary)
            }
            ForEach(Catalog.Unit.allCases, id: \.self) { unit in
                Section(unit.rawValue) {
                    ForEach(About.credits(for: unit), id: \.self) { Text($0) }
                }
            }
            Section("Licences") {
                Text(About.packages)
                ForEach(About.requiredNotices, id: \.self) { Text($0).font(.caption) }
            }
        }.formStyle(.grouped)
    }
}

struct PackagesView: View {
    @State private var choosing = false
    @State private var results: [(Offline.Package, Offline.State)] = []
    @State private var message = "Choose the folder that holds downloaded packages. Files are only read and hashed here."

    var body: some View {
        Form {
            Section {
                Text("Offline packages").font(.largeTitle.bold())
                HStack {
                    Text(results.isEmpty ? message : Offline.summary(results).label)
                    Spacer()
                    Button("Choose folder…") { choosing = true }
                }
            }
            if !results.isEmpty {
                Section("Expected by the Windows offline cache") {
                    ForEach(results, id: \.0.file) { package, state in
                        LabeledContent(package.name) { Text(state.label) }
                    }
                }
            }
        }
        .formStyle(.grouped)
        .fileImporter(isPresented: $choosing, allowedContentTypes: [.folder]) { result in
            guard let folder = try? result.get() else { message = "No folder chosen"; return }
            let access = folder.startAccessingSecurityScopedResource()
            Task {
                defer { if access { folder.stopAccessingSecurityScopedResource() } }
                do { results = try await Task.detached { try Offline.scan(folder: folder) }.value }
                catch { results = []; message = "Cannot read that folder. Nothing is ready." }
            }
        }
    }
}
