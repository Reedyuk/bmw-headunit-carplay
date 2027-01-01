import SwiftUI
import UniformTypeIdentifiers

@main struct Studio: App {
    @NSApplicationDelegateAdaptor(StudioDelegate.self) var delegate
    var body: some Scene { Settings { EmptyView() } }
}

@MainActor final class StudioDelegate: NSObject, NSApplicationDelegate {
    private var window: NSWindow?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let window = NSWindow(contentViewController: NSHostingController(rootView: Root()))
        window.title = "BMW Headunit Studio"
        window.setContentSize(NSSize(width: 920, height: 780))
        window.center()
        window.isReleasedWhenClosed = false
        self.window = window
        window.makeKeyAndOrderFront(nil)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}

enum Destination: Int, CaseIterable {
    case diagnostics, device, radxa, disks, units, packages, about

    var title: String { ["Diagnostics", "Device", "Radxa", "Disks", "Units", "Packages", "About"][rawValue] }
}

struct Root: View {
    @State private var destination = Destination.diagnostics
    @StateObject private var link: WiredLink
    @StateObject private var unit: UnitActions
    @StateObject private var media: MediaList
    @StateObject private var radxa: RadxaCheck
    @StateObject private var write: DiskWrite

    init() {
        let scripted = ProcessInfo.processInfo.arguments.contains("--scripted-unit")
        let wired = WiredLink(transport: scripted ? ScriptedTransport() : WiredTransport())
        _link = StateObject(wrappedValue: wired)
        _media = StateObject(wrappedValue: MediaList(source: scripted ? ScriptedMedia() : DiskutilMedia()))
        _radxa = StateObject(wrappedValue: RadxaCheck(source: scripted ? ScriptedRadxa() : EngineRadxa()))
        _write = StateObject(wrappedValue: DiskWrite(writer: scripted ? ScriptedDiskWriter() : EngineDiskWriter()))
        _unit = StateObject(wrappedValue: scripted ? ScriptedUnit() : RealUnit { [unowned wired] in
            wired.address.map { ("\($0)", Int(wired.port?.rawValue ?? 22)) }
        })
    }

    private func move(_ step: Int) {
        let all = Destination.allCases
        destination = all[(destination.rawValue + step + all.count) % all.count]
    }

    /// Keyboard access to every destination: Command-1 to 7 and Control-Tab / Control-Shift-Tab.
    private var shortcuts: some View {
        ZStack {
            ForEach(Destination.allCases, id: \.self) { d in
                Button("Show \(d.title)") { destination = d }
                    .keyboardShortcut(KeyEquivalent(Character(String(d.rawValue + 1))), modifiers: .command)
            }
            Button("Next tab") { move(1) }.keyboardShortcut(.tab, modifiers: .control)
            Button("Previous tab") { move(-1) }.keyboardShortcut(.tab, modifiers: [.control, .shift])
        }.opacity(0).frame(width: 0, height: 0).accessibilityHidden(true)
    }

    var body: some View {
        TabView(selection: $destination) {
            Manual(link: link).tabItem { Text("Diagnostics") }.tag(Destination.diagnostics)
            DeviceView(link: link, unit: unit, media: media).tabItem { Text("Device") }.tag(Destination.device)
            RadxaView(radxa: radxa, media: media).tabItem { Text("Radxa") }.tag(Destination.radxa)
            DisksView(write: write, media: media).tabItem { Text("Disks") }.tag(Destination.disks)
            CatalogView().tabItem { Text("Units") }.tag(Destination.units)
            PackagesView().tabItem { Text("Packages") }.tag(Destination.packages)
            AboutView().tabItem { Text("About") }.tag(Destination.about)
        }.frame(minWidth: 800, minHeight: 700)
            .background(shortcuts)
            .onAppear { link.start() }
            .onChange(of: link.status) { unit.linkChanged(link.status) }
            .onReceive(NotificationCenter.default.publisher(for: NSApplication.willTerminateNotification)) { _ in
                unit.shutdown()
                link.close()
            }
    }
}

enum Engine {
    struct Link: Decodable {
        let stack, ipv4, linkLocal: Bool
        let state: String
        var lines: [String] {
            var values = [stack ? "IPv4 active on this Mac" : "No active IPv4 interface"]
            if state != "missing" {
                values.append(state == "up" ? "Ethernet link up" : "Ethernet link down")
                values.append(linkLocal ? "Link-local IPv4 assigned" : ipv4 ? "IPv4 assigned" : "No IPv4 assigned")
            }
            return values
        }
    }
    struct Import: Decodable { let findings: [String] }

    static func run<T: Decodable>(_ action: String, adapter: String = "", file: URL? = nil) async throws -> T {
        try await Task.detached {
            guard let executable = Bundle.main.url(forAuxiliaryExecutable: "studio-check") else {
                throw CocoaError(.fileNoSuchFile)
            }
            let process = Process()
            let output = Pipe()
            process.executableURL = executable
            process.arguments = [action]
            process.standardOutput = output
            process.standardError = FileHandle.nullDevice
            let access = file?.startAccessingSecurityScopedResource() ?? false
            defer { if access { file?.stopAccessingSecurityScopedResource() } }
            if let file {
                guard try file.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile == true else {
                    throw CocoaError(.fileReadUnsupportedScheme)
                }
                let input = try FileHandle(forReadingFrom: file)
                defer { try? input.close() }
                process.standardInput = input
                try process.run()
            } else {
                let input = Pipe()
                process.standardInput = input
                try process.run()
                try input.fileHandleForWriting.write(contentsOf: Data(adapter.utf8))
                try input.fileHandleForWriting.close()
            }
            let data = output.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()
            guard process.terminationStatus == 0 else { throw CocoaError(.fileReadCorruptFile) }
            return try JSONDecoder().decode(T.self, from: data)
        }.value
    }
}

struct Diagnostics: View {
    let adapter: String
    @Binding var readings: [String]
    @State private var refresh = 0
    @State private var choosing = false
    @State private var busy = false
    @State private var findings: [String] = []
    @State private var message = ""

    var body: some View {
        Section("This Mac") {
            HStack {
                VStack(alignment: .leading) {
                    if readings.isEmpty { Text("Checking interfaces…") }
                    ForEach(readings, id: \.self) { Text($0) }
                }
                Spacer()
                Button("Check again") { refresh += 1 }
            }
        }.task(id: "\(adapter)-\(refresh)") {
            readings = []
            do {
                let result: Engine.Link = try await Engine.run("link", adapter: adapter)
                if !Task.isCancelled { readings = result.lines }
            } catch {
                if !Task.isCancelled { readings = ["Local interface check unavailable"] }
            }
        }
        Section("Imported evidence") {
            HStack {
                Label("Windows log ZIP or text log • 32 MiB maximum", systemImage: "doc.text.magnifyingglass")
                Spacer()
                Button("Open log…") { choosing = true }.disabled(busy)
            }
            if busy {
                ProgressView()
            } else if findings.isEmpty && message.isEmpty {
                Text("No log loaded. A Mac report is available without a device.").foregroundStyle(.secondary)
            }
            if !message.isEmpty { Text(message) }
            ForEach(findings, id: \.self) { Text($0).fixedSize(horizontal: false, vertical: true) }
            if let report = Report.imported(findings) {
                HStack {
                    Button("Clear") { findings = [] }
                    Spacer()
                    ReportButton(report: report)
                }
            }
        }.fileImporter(isPresented: $choosing, allowedContentTypes: [.zip, .plainText, UTType(filenameExtension: "log") ?? .text]) { result in
            Task { @MainActor in
                busy = true
                message = ""
                findings = []
                defer { busy = false }
                do {
                    let data: Engine.Import = try await Engine.run("inspect", file: result.get())
                    findings = data.findings
                    if findings.isEmpty { message = "No supported evidence found. Unit health is unknown." }
                } catch {
                    message = "Cannot read log. Check file access, format and size."
                }
            }
        }
    }
}
