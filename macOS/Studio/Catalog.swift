import Foundation

/// The supported unit families and tools from the Windows catalog (src/gui.rs APPS).
/// No entry is actionable on the Mac; Checks/catalog.sh compares this list with the Windows source.
enum Catalog {
    static let windowsVersion = "1.3.3"

    enum Unit: String, CaseIterable {
        case nbt = "NBT (iDrive 4)"
        case evo = "NBT EVO (iDrive 5 / 6)"
        case entryNav2 = "EntryNav2"
        case mgu = "iDrive 7 / 8 (MGU)"
        case cic = "CIC (iDrive 3)"
    }

    enum Kind {
        case installer, repair, externalTool, inCarStore

        var note: String {
            switch self {
            case .installer: "Installs on Windows only. No Mac installer."
            case .repair: "Repair runs on Windows only. No Mac repair."
            case .externalTool: "Opens another tool on Windows. No Mac handoff."
            case .inCarStore: "In-car offering, chosen in the car's store. Never a Mac install."
            }
        }
    }

    struct Entry: Identifiable {
        let id: String
        let unit: Unit
        let name: String
        let credit: String
        let kind: Kind
        var detail: String? = nil
        var availability: String { "Not available on Mac · " + kind.note + (detail.map { " " + $0 } ?? "") }
    }

    struct Access: Identifiable {
        let name, family, prerequisite: String
        var id: String { name }
        var availability: String { "Not available on Mac · Nothing is launched. New access methods are out of scope." }
    }

    /// The five access-related Windows entries and what each needs.
    static let access: [Access] = [
        .init(name: "Turn SSH on (once per car)", family: Unit.evo.rawValue, prerequisite: "Windows SSH unlocker and a wired ENET connection"),
        .init(name: "Turn SSH on (until restart)", family: Unit.evo.rawValue, prerequisite: "Bavarian SSH Client, a Windows download"),
        .init(name: "1. Turn SSH on (once per car)", family: Unit.mgu.rawValue, prerequisite: "Windows MGU-SSH tool"),
        .init(name: "Access media", family: Unit.nbt.rawValue, prerequisite: "FAT32 USB stick holding the unlock file, started from iDrive Software update"),
        .init(name: "Access configuration", family: Unit.nbt.rawValue, prerequisite: "Make SSH permanent on the Windows NBT Open SSH page"),
    ]

    static let entries: [Entry] = [
        .init(id: "app-nbt", unit: .nbt, name: "CarPlay + Android Auto", credit: "valinet, JayJay3071, nanaisu (nbt-aacp)", kind: .installer),
        .init(id: "app-nbt-wireless", unit: .nbt, name: "Wireless, no phone cable", credit: "valinet, JayJay3071, nanaisu (nbt-aacp)", kind: .installer, detail: "Needs a supported USB Wi-Fi stick and SSH that works without the unlock stick. Wired CarPlay stays available."),
        .init(id: "app-nbt-mynbt", unit: .nbt, name: "myNBT Apps (pick yours)", credit: "Kammelleon (myNBT-iD4-Apps)", kind: .externalTool, detail: "It opens the third-party myNBT Apps Manager, a Windows .exe with no Mac build. Nothing is launched."),
        .init(id: "app-nbt-off", unit: .nbt, name: "NBT restarts again and again", credit: "esysmax", kind: .repair, detail: "Guidance only. The Windows tool writes one file to a FAT32 USB stick. The Mac never creates or changes media."),
        .init(id: "app-nbt-knob", unit: .nbt, name: "iDrive controller fix", credit: "esysmax", kind: .repair),
        .init(id: "app-nbt-online", unit: .nbt, name: "BMW online services", credit: "esysmax", kind: .repair),
        .init(id: "app-evo-ssh", unit: .evo, name: "Turn SSH on (once per car)", credit: "Xayanix (nbt-evo-ssh-unlocker)", kind: .externalTool, detail: "No new access method is added on Mac."),
        .init(id: "app-evo-bavssh", unit: .evo, name: "Turn SSH on (until restart)", credit: "ssh.bavarian-aa.uk (Bavarian SSH Client, free)", kind: .externalTool, detail: "No new access method is added on Mac."),
        .init(id: "app-evo-cpa", unit: .evo, name: "CarPlay Advanced Settings", credit: "st1ng (nbtevo-carplay-advanced)", kind: .installer),
        .init(id: "app-evo-aa", unit: .evo, name: "Android Auto", credit: "nanaisu (NBT-AAD)", kind: .installer),
        .init(id: "app-evo-id4", unit: .evo, name: "NBT Evo ID4 (iDrive 4 only)", credit: "Kordoff @ Cars Done (NBT-EVO-ID4-AACP)", kind: .installer),
        .init(id: "app-evo-hud", unit: .evo, name: "HUD Plus", credit: "LeongKY (HUD Plus)", kind: .installer),
        .init(id: "app-evo-id6", unit: .evo, name: "ID6 Apps (pick yours)", credit: "CalgonDD (Custom-ID6-Apps)", kind: .externalTool, detail: "Applies to ID6 only. The external installer is a Windows x64 build and is not launched."),
        .init(id: "app-en-aa", unit: .entryNav2, name: "Android Auto", credit: "Jiraiya43 (EntryNav2-Android-Auto)", kind: .installer),
        .init(id: "app-en-cp", unit: .entryNav2, name: "Apple CarPlay", credit: "Oğuz Karcan (EntryNav2-CarPlay)", kind: .installer),
        .init(id: "app-en-boost", unit: .entryNav2, name: "BoostDeck", credit: "CallMeLewis (EntryNav-Apps)", kind: .installer),
        .init(id: "app-en-shift", unit: .entryNav2, name: "ShiftDeck", credit: "CallMeLewis (EntryNav-Apps)", kind: .installer),
        .init(id: "app-en-codes", unit: .entryNav2, name: "Engine Fault Codes", credit: "CallMeLewis (EntryNav-Apps)", kind: .installer),
        .init(id: "app-mgu-ssh", unit: .mgu, name: "1. Turn SSH on (once per car)", credit: "cauliflowermossgrape (idrive7-8-ssh-root, MGU-SSH)", kind: .externalTool, detail: "No new access method is added on Mac."),
        .init(id: "app-mgu-store", unit: .mgu, name: "2. mgu Store (every app below)", credit: "Robert Nisipeanu and IterioDev (mgu-store)", kind: .externalTool, detail: "Store setup and removal need a Windows installer. Apps are managed in the car afterwards."),
        .init(id: "app-mgu-redline", unit: .mgu, name: "Redline, G-Force, timers, dyno", credit: "cauliflowermossgrape (idrive7-apps)", kind: .inCarStore),
        .init(id: "app-mgu-vitals", unit: .mgu, name: "M Vitals, Live Data, Service", credit: "cauliflowermossgrape (idrive7-apps)", kind: .inCarStore),
        .init(id: "app-mgu-edrive", unit: .mgu, name: "eDrive", credit: "cauliflowermossgrape (idrive7-apps)", kind: .inCarStore),
        .init(id: "app-mgu-scan", unit: .mgu, name: "Fault Scanner, Engine Config, Ambient", credit: "cauliflowermossgrape (idrive7-apps)", kind: .inCarStore),
        .init(id: "app-mgu-doom", unit: .mgu, name: "Doom", credit: "cauliflowermossgrape (idrive7-apps)", kind: .inCarStore),
        .init(id: "app-mgu-maps", unit: .mgu, name: "Maps on cluster", credit: "Robert Nisipeanu (idrive-apps)", kind: .inCarStore),
        .init(id: "app-mgu-more", unit: .mgu, name: "car-apps, System Monitor", credit: "IterioDev (car-apps), hexlay (idrive7-system-monitor)", kind: .inCarStore),
        .init(id: "cic-aa", unit: .cic, name: "Android Auto (AAPlugin)", credit: "josemalm32 (bmw-cic-androidauto)", kind: .installer),
        .init(id: "cic-cp", unit: .cic, name: "Apple CarPlay (CPPlugin)", credit: "bmw-cic-mmi contributors", kind: .installer),
    ]

    static func entries(for unit: Unit) -> [Entry] { entries.filter { $0.unit == unit } }
}

enum About {
    static let maker = "esysmax"
    static let makerURL = URL(string: "https://esysmax.com")!
    static let licence = "GPL-3.0-only, no warranty. Free for everyone, no licence or account needed."
    static let packages = "The packages listed in the catalog are not part of this app and carry their own licences, including the PolyForm Noncommercial License 1.0.0 for several."
    static let requiredNotices = [
        "Required Notice: Copyright (c) 2026 the NBT Android Auto contributors",
        "Required Notice: Copyright (c) 2026 Valentin Radu <valentin.radu@valinet.ro>",
        "Required Notice: Copyright (c) 2026 JayJay3071 and the NBT Android Auto contributors",
        "Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto)",
    ]

    static let makerTools = "iDrive controller fix · BMW online services fix · Make SD card, Make it normal again · Wi-Fi list and one-click set-up for the Radxa · Install for someone · Check, with a code and the next step for every error"
    static let extraCredits: [Catalog.Unit: [String]] = [
        .nbt: ["HU Tool's author (NBT-SSH unlock file in Open SSH, with permission)"],
        .evo: ["Bavarian SSH Client's author (Bavarian SSH Client, free)"],
    ]

    /// Unique credits per family, in catalog order.
    static func credits(for unit: Catalog.Unit) -> [String] {
        var seen = Set<String>()
        let listed = Catalog.entries(for: unit).map(\.credit).filter { $0 != maker && seen.insert($0).inserted }
        return listed + (extraCredits[unit] ?? [])
    }

    static func version(_ bundle: Bundle = .main) -> String {
        let short = bundle.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "unknown"
        let build = bundle.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "unknown"
        return "\(short) (build \(build))"
    }
}
