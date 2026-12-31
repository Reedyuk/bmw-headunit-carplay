import SwiftUI

@main struct Studio: App {
    var body: some Scene {
        WindowGroup("BMW Headunit Studio") { StudioWindow() }
            .defaultSize(width: 960, height: 640)
            .commands { NavigationCommands() }
    }
}

extension FocusedValues {
    @Entry var navigate: ((Page) -> Void)?
}

struct NavigationCommands: Commands {
    @FocusedValue(\.navigate) var navigate

    var body: some Commands {
        CommandMenu("Navigate") {
            ForEach(Array(Page.allCases.enumerated()), id: \.offset) { index, item in
                Button(item.rawValue) { navigate?(item) }
                    .keyboardShortcut(KeyEquivalent(Character(String(index + 1))))
                    .disabled(navigate == nil)
            }
        }
    }
}

enum Page: String, CaseIterable {
    case overview = "Overview", apps = "Applications", configuration = "Configuration"
    case diagnostics = "Diagnostics", tools = "Tools", settings = "Settings"

    var icon: String {
        switch self {
        case .overview: "car.side"
        case .apps: "square.grid.2x2"
        case .configuration: "slider.horizontal.3"
        case .diagnostics: "waveform.path.ecg"
        case .tools: "wrench.and.screwdriver"
        case .settings: "gearshape"
        }
    }
}

struct StudioWindow: View {
    @State private var manual = false

    var body: some View {
        if manual { Manual(manual: $manual) }
        else { Dashboard(manual: $manual) }
    }
}

struct Dashboard: View {
    @Binding var manual: Bool
    @State private var page: Page? = .overview
    @State private var connected = true
    @State private var check: CheckState = .idle
    @State private var installed = false
    @State private var interrupted = false
    @State private var confirming = false
    @State private var interruptNext = false
    @State private var dark: Bool? = nil
    @State private var log = ["Demo started • NBT connected"]

    @State private var failNext = CommandLine.arguments.contains("--fail-first-check")

    var status: String {
        if check == .running { return "Checking head unit…" }
        if check == .failed { return "Check failed • Try again" }
        if interrupted { return connected ? "Reconnected • Check again to verify" : "Outcome unknown • Reconnect and check again" }
        if !connected { return "Disconnected" }
        return check == .passed ? "Check passed" : "Connected • Check required"
    }

    var body: some View {
        NavigationSplitView {
            List(Page.allCases, id: \.self, selection: $page) { item in
                Label(item.rawValue, systemImage: item.icon).tag(item)
            }
            .navigationSplitViewColumnWidth(min: 185, ideal: 210)
            .safeAreaInset(edge: .bottom) {
                Label("Demo mode", systemImage: "play.circle.fill")
                    .foregroundStyle(.blue).padding()
            }
        } detail: {
            ScrollView {
                VStack(alignment: .leading, spacing: 22) {
                    Text((page ?? .overview).rawValue).font(.largeTitle.bold()).accessibilityIdentifier("heading-" + (page ?? .overview).rawValue).accessibilityAddTraits(.isHeader)
                    HStack(spacing: 20) {
                        Image(systemName: "car.side.fill").font(.system(size: 52))
                            .accessibilityHidden(true)
                        VStack(alignment: .leading, spacing: 7) {
                            Text("BMW NBT · iDrive 4").font(.title2.bold())
                            Text(status)
                            Text("Simulated ENET connection").opacity(0.8)
                        }
                        Spacer()
                    }
                    .padding(26).foregroundStyle(.white)
                    .background(LinearGradient(colors: [Color(red: 0.03, green: 0.11, blue: 0.23), .blue], startPoint: .leading, endPoint: .bottomTrailing), in: RoundedRectangle(cornerRadius: 18))
                    content
                    Divider()
                    Text("Demo only. All changes stay in this window. No vehicle is contacted.")
                        .foregroundStyle(.secondary)
                }.padding(32).frame(maxWidth: 840, alignment: .leading)
            }
            .navigationTitle("BMW Headunit Studio")
        }
        .focusedSceneValue(\.navigate, { page = $0 })
        .onChange(of: status) { _, message in
            AccessibilityNotification.Announcement(message).post()
        }
        .frame(minWidth: 800, minHeight: 540)
        .preferredColorScheme(dark.map { $0 ? .dark : .light })
        .alert("Simulate CarPlay " + (installed ? "removal?" : "installation?"), isPresented: $confirming) {
            Button("Cancel", role: .cancel) {}
            Button("Confirm") { change() }
        } message: { Text("Target: demo NBT · iDrive 4") }
    }

    @ViewBuilder var content: some View {
        switch page ?? .overview {
        case .overview:
            Text("Getting started").font(.title2.bold())
            Text("Check the simulated head unit, then open Applications to manage CarPlay.")
            controls
            Button("Manual ENET") { manual = true }.disabled(check == .running)
            Text("Leaving Demo mode clears this simulated session.").foregroundStyle(.secondary)
        case .apps:
            HStack {
                Label("Apple CarPlay", systemImage: "car.fill").font(.headline)
                Spacer()
                if check == .passed {
                    Text(installed ? "Installed" : "Available")
                    Button(installed ? "Remove…" : "Install…") { confirming = true }
                        .buttonStyle(.borderedProminent)
                } else { Button("Review connection") { page = .overview } }
            }
        case .configuration:
            Text("Head unit configuration").font(.headline)
            LabeledContent("Generation", value: "Original NBT")
            LabeledContent("CarPlay", value: check == .passed ? (installed ? "Enabled" : "Inactive") : "Check required")
            Button("Manage applications") { page = .apps }
        case .diagnostics:
            controls
            ReportButton(report: .demo(connected: connected, check: check, interrupted: interrupted, installed: installed))
            Text("Session history").font(.headline)
            ForEach(log.indices.reversed(), id: \.self) { index in Text(log[index]) }
        case .tools:
            Toggle("Interrupt the next simulated installation or removal", isOn: $interruptNext)
            Text("After an interruption, reconnect and run a new check to verify the result.")
            Button("Reset demo") {
                connected = true
                check = .idle
                installed = false
                interrupted = false
                interruptNext = false
                log = ["Demo reset"]
                page = .overview
            }.disabled(check == .running)
        case .settings:
            Picker("Appearance", selection: $dark) {
                Text("System").tag(nil as Bool?)
                Text("Light").tag(Optional(false))
                Text("Dark").tag(Optional(true))
            }.pickerStyle(.segmented)
            Text("Updates are unavailable in this offline prototype.")
        }
    }

    var controls: some View {
        HStack {
            if connected {
                if check == .running {
                    ProgressView().controlSize(.small)
                }
                Button("Run check", action: runCheck)
                    .buttonStyle(.borderedProminent).disabled(check == .running)
                if check == .passed { Button("Open Applications") { page = .apps } }
                Button("Disconnect") {
                    connected = false
                    check = .idle
                    log.append("Disconnected")
                }.disabled(check == .running)
            } else {
                Button("Reconnect") {
                    connected = true
                    log.append("Reconnected • Check required")
                }.buttonStyle(.borderedProminent)
            }
        }
    }

    func runCheck() {
        guard check != .running, connected else { return }
        check = .running
        let fixture = failNext ? "demo-unknown" : "demo-nbt"
        failNext = false
        Task {
            do {
                try await DemoCheck.run(fixture) {
                    log.append("Identifying head unit")
                }
                check = .passed
                interrupted = false
                log.append(installed ? "Verified • CarPlay installed" : "Verified • CarPlay absent")
            } catch {
                check = .failed
                log.append("Could not verify the simulated head unit")
            }
        }
    }

    func change() {
        guard connected && check == .passed else { return }
        if interruptNext {
            interrupted = true
            interruptNext = false
            connected = false
            check = .idle
            log.append("Interrupted • Outcome unknown")
            page = .overview
        } else {
            installed.toggle()
            log.append(installed ? "Installation verified" : "Removal verified")
        }
    }
}
