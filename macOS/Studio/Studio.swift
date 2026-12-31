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
    @State private var target: DemoTarget = .first
    @State private var inventory = DemoInventory()
    private var installed: Set<DemoPackage> { inventory.installed(on: target) }
    private var ready: Bool { connected && check.verified && target != .evo }
    @State private var interrupted = false
    private struct PendingChange {
        let target: DemoTarget
        let package: DemoPackage
        let installing: Bool

        var title: String {
            (installing ? "Install " : "Remove ") + package.rawValue + (installing ? " on " : " from ") + target.rawValue + "?"
        }
    }
    @State private var pending: PendingChange?
    @State private var showingCIC = false
    @State private var interruptNext = false
    @State private var dark: Bool? = nil
    @State private var log = ["Demo started • NBT A connected"]

    @State private var failNext = CommandLine.arguments.contains("--fail-first-check")

    var status: String {
        if check == .installing { return "Installing simulated package…" }
        if check == .removing { return "Removing simulated package…" }
        if check == .verifying { return "Verifying simulated package…" }
        if check == .installed { return "Installation verified" }
        if check == .removed { return "Removal verified" }
        if check == .retained { return check.rawValue }
        if check == .unverified { return "Outcome unknown • Run a fresh check" }
        if check == .running { return "Checking head unit…" }
        if check == .unsupported { return "Unsupported for original NBT actions" }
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
                            Text("BMW " + target.rawValue).font(.title2.bold())
                            Text(status)
                            Text("Simulated ENET connection").opacity(0.8)
                        }
                        Spacer()
                    }
                    .padding(26).foregroundStyle(.white)
                    .background(LinearGradient(colors: [Color(red: 0.03, green: 0.11, blue: 0.23), .blue], startPoint: .leading, endPoint: .bottomTrailing), in: RoundedRectangle(cornerRadius: 18))
                    if check.busy && check != .running {
                        ProgressView(value: check == .verifying ? 2 : 1, total: 3)
                            .accessibilityLabel(status)
                    }
                    content
                    Divider()
                    Text("Demo only. All changes stay in this window. No vehicle is contacted.")
                        .foregroundStyle(.secondary)
                }.padding(32).frame(maxWidth: 840, alignment: .leading)
            }
            .navigationTitle("BMW Headunit Studio")
        }
        .sheet(isPresented: $showingCIC) { CICDemo() }
        .focusedSceneValue(\.navigate, { page = $0 })
        .onChange(of: status) { _, message in
            AccessibilityNotification.Announcement(message).post()
        }
        .frame(minWidth: 800, minHeight: 540)
        .preferredColorScheme(dark.map { $0 ? .dark : .light })
        .alert(pending?.title ?? "", isPresented: Binding(
            get: { pending != nil },
            set: { if !$0 { pending = nil } }
        ), presenting: pending) { request in
            Button("Cancel", role: .cancel) {}
            if request.installing {
                Button("Confirm") { change(request) }
            } else {
                Button("Remove package", role: .destructive) { change(request) }
            }
        } message: { request in
            Text(request.installing ? "Only this demo session will change."
                 : request.package == .original ? "This removes both apps and bundled wireless support from this simulated unit. You can reinstall the package later." : "Only the selected demo package will be removed.")
        }
    }

    @ViewBuilder var content: some View {
        switch page ?? .overview {
        case .overview:
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 110))]) {
                ForEach(DemoTarget.allCases, id: \.self) { unit in
                    Button(unit.rawValue) {
                        target = unit
                        check = .idle
                        interrupted = false
                        interruptNext = false
                        connected = true
                        log.append(unit.rawValue + " selected • Check required")
                    }
                    .disabled(check.busy || target == unit)
                }
            }
            if target == .entry {
                Picker("Simulate failed check", selection: $inventory.blockedEntryPackage) {
                    Text("None").tag(nil as DemoPackage?)
                    ForEach(target.catalog, id: \.self) { package in
                        Text(package.rawValue).tag(Optional(package))
                    }
                }
                .pickerStyle(.menu)
                .accessibilityIdentifier("Simulate failed check")
                .disabled(check.busy)
                .onChange(of: inventory.blockedEntryPackage) { check = .idle }
            }
            if target == .id5 {
                Toggle("Simulate working CarPlay", isOn: $inventory.id5CarPlay)
                    .disabled(check.busy)
                    .onChange(of: inventory.id5CarPlay) { check = .idle }
            }
            Text(check == .unsupported ? "Select a known generation and run a new check." : "Check the selected unit to see its simulated applications.")
            controls
            Button("Manual ENET") { manual = true }.disabled(check.busy)
            Text("Leaving Demo mode clears this simulated session.").foregroundStyle(.secondary)
        case .apps:
            if ready {
                ForEach(target.catalog, id: \.self) { package in
                    packageRow(package)
                }
                if target == .entry {
                    Text("Android Auto and Apple CarPlay can coexist. CarPlay uses USB. Android Auto supports USB or compatible Wi-Fi.")
                        .foregroundStyle(.secondary)
                }
                if target == .id6 {
                    Text("ID6 Apps uses an external Windows installer.").foregroundStyle(.secondary)
                }
                if target.catalog.contains(.original) {
                    Label("Wireless support is included. A compatible USB Wi-Fi adapter is required.", systemImage: "wifi")
                        .foregroundStyle(.secondary)
                }
            } else if !check.busy {
                Button("Review connection") { page = .overview }
            }
        case .configuration:
            Text("Head unit configuration").font(.headline)
            LabeledContent("Generation", value: target.expected == .nbt ? "Original NBT" : target.rawValue)
            if ready {
                ForEach(target.catalog, id: \.self) { package in
                    LabeledContent(package.rawValue, value: installed.contains(package) ? "Installed" : "Absent")
                }
            } else { Text(status) }
            Button("Manage applications") { page = .apps }
        case .diagnostics:
            controls
            ReportButton(report: .demo(target: target, connected: connected, check: check, interrupted: interrupted, verifiedInstallation: ready ? installed : nil))
            Text("Session history").font(.headline)
            ForEach(log.indices.reversed(), id: \.self) { index in Text(log[index]) }
        case .tools:
            Button("CIC media demo") { showingCIC = true }.disabled(check.busy)
            Text("Explore iDrive 3 USB workflows without a vehicle or drive.").foregroundStyle(.secondary)
            Divider()
            Toggle("Interrupt the next simulated installation or removal", isOn: $interruptNext).disabled(check.busy)
            Text("After an interruption, reconnect and run a new check to verify the result.")
            Button("Reset demo") {
                connected = true
                check = .idle
                inventory = DemoInventory()
                target = .first
                interrupted = false
                interruptNext = false
                log = ["Demo reset"]
                page = .overview
            }.disabled(check.busy)
        case .settings:
            Picker("Appearance", selection: $dark) {
                Text("System").tag(nil as Bool?)
                Text("Light").tag(Optional(false))
                Text("Dark").tag(Optional(true))
            }.pickerStyle(.segmented)
            Text("Updates are unavailable in this offline prototype.")
        }
    }

    private func packageRow(_ package: DemoPackage) -> some View {
        let present = installed.contains(package)
        let action = present ? "Remove" : "Install"
        return HStack {
            Text(package.rawValue).font(.headline)
            Spacer()
            if let reason = inventory.restriction(package, on: target) {
                Text(reason).foregroundStyle(.secondary)
            } else {
                Text(present ? "Installed" : "Available")
                Button(action + "…") {
                    pending = PendingChange(target: target, package: package, installing: !present)
                }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier(target.catalog.count > 1 ? action + " " + package.rawValue : action + "…")
            }
        }
    }

    var controls: some View {
        HStack {
            if connected {
                if check == .running {
                    ProgressView().controlSize(.small)
                }
                Button("Run check", action: runCheck)
                    .buttonStyle(.borderedProminent).disabled(check.busy)
                if ready { Button("Open Applications") { page = .apps } }
                Button("Disconnect") {
                    connected = false
                    check = .idle
                    log.append("Disconnected")
                }.disabled(check.busy)
            } else {
                Button("Reconnect") {
                    connected = true
                    log.append("Reconnected • Check required")
                }.buttonStyle(.borderedProminent)
            }
        }
    }

    func runCheck() {
        guard !check.busy, connected else { return }
        check = .running
        let requested = target
        let fixture = failNext ? "demo-unknown" : requested.fixture
        failNext = false
        Task {
            do {
                let result = try await DemoCheck.run(fixture) {
                    log.append("Identifying head unit")
                }
                guard connected, target == requested else { return }
                guard result == requested.expected, requested != .evo else {
                    check = .unsupported
                    log.append(requested.rawValue + " • Unsupported for original NBT actions")
                    return
                }
                check = .passed
                interrupted = false
                log.append(requested.rawValue + " • Installed packages: " + String(installed.count))
            } catch {
                check = .failed
                log.append("Could not verify the simulated head unit")
            }
        }
    }

    private func change(_ request: PendingChange) {
        guard ready, request.target == target, request.installing != installed.contains(request.package),
              inventory.restriction(request.package, on: target) == nil else { return }
        let unit = request.target
        let installing = request.installing
        let operation = installing ? "Installation" : "Removal"
        check = installing ? .installing : .removing
        log.append(unit.rawValue + " • " + request.package.rawValue + " • " + operation + " started")
        Task {
            // Pace the in-memory simulation so both phases are visible.
            try? await Task.sleep(for: .milliseconds(850))
            guard connected, target == unit else { return }
            if interruptNext {
                interruptNext = false
                interrupted = true
                connected = false
                check = .idle
                log.append("Interrupted • Outcome unknown")
                page = .overview
                return
            }
            apply(request)
            await verifyChange(request)
        }
    }

    private func apply(_ request: PendingChange) {
        #if DEBUG
        if !request.installing && CommandLine.arguments.contains("--simulate-retained-package") { return }
        #endif
        inventory.apply(request.package, on: request.target, installing: request.installing)
    }

    private func verifyChange(_ request: PendingChange) async {
        let unit = request.target
        let installing = request.installing
        check = .verifying
        try? await Task.sleep(for: .milliseconds(650))
        var fixture = unit.fixture
        #if DEBUG
        if CommandLine.arguments.contains("--fail-verification") { fixture = "demo-unknown" }
        #endif
        let result = try? await DemoCheck.run(fixture) {
            log.append(unit.rawValue + " • Verifying package state")
        }
        guard connected, target == unit else { return }
        if result == unit.expected, !installing, installed.contains(request.package) {
            check = .retained
            log.append(unit.rawValue + " • " + check.rawValue)
            return
        }
        guard result == unit.expected, installed.contains(request.package) == installing else {
            check = .unverified
            log.append(unit.rawValue + " • Verification failed")
            return
        }
        check = installing ? .installed : .removed
        log.append(unit.rawValue + (installing ? " • Installation verified" : " • Removal verified"))
    }
}
