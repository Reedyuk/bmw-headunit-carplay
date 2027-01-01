import Foundation

// Compares the Mac catalog with the Windows source. Arguments: src/gui.rs, Cargo.toml. No GUI or vehicle required.
@main enum CatalogCheck {
    static func main() throws {
        let args = CommandLine.arguments
        let gui = try String(contentsOfFile: args[1], encoding: .utf8)
        let cargo = try String(contentsOfFile: args[2], encoding: .utf8)

        let row = try NSRegularExpression(pattern: #"app!\("([^"]+)", (\w+), "([^"]+)", "([^"]+)""#)
        let windows = row.matches(in: gui, range: NSRange(gui.startIndex..., in: gui)).map { match in
            (1...4).map { String(gui[Range(match.range(at: $0), in: gui)!]) }
        }
        precondition(!windows.isEmpty, "Windows catalog not found")
        let units = ["Nbt": Catalog.Unit.nbt, "Evo": .evo, "EntryNav2": .entryNav2, "Mgu": .mgu]
        for w in windows {
            guard let mac = Catalog.entries.first(where: { $0.id == w[0] }) else { fatalError("Missing \(w[0])") }
            precondition(mac.unit == units[w[1]], "Family differs for \(w[0])")
            precondition(mac.name == w[2], "Name differs for \(w[0])")
            precondition(mac.credit == w[3], "Credit differs for \(w[0])")
        }
        let extra = Catalog.entries.filter { e in e.unit != .cic && !windows.contains { $0[0] == e.id } }
        precondition(extra.isEmpty, "Not in Windows: \(extra.map(\.id))")
        precondition(Set(Catalog.entries.map(\.id)).count == Catalog.entries.count, "Duplicate ids")
        for unit in Catalog.Unit.allCases {
            precondition(!Catalog.entries(for: unit).isEmpty, "Empty family \(unit)")
            precondition(!About.credits(for: unit).isEmpty, "No credits for \(unit)")
        }

        let version = try NSRegularExpression(pattern: #"(?m)^version = "([^"]+)""#)
        let m = version.firstMatch(in: cargo, range: NSRange(cargo.startIndex..., in: cargo))!
        precondition(String(cargo[Range(m.range(at: 1), in: cargo)!]) == Catalog.windowsVersion, "Windows version differs")

        for notice in About.requiredNotices {
            precondition(gui.contains(notice), "Notice differs")
        }
        for unit in Catalog.Unit.allCases {
            precondition(gui.contains("(\"\(unit.rawValue)\", &["), "Credit family \(unit.rawValue) missing in Windows About")
        }
        for tool in About.makerTools.components(separatedBy: " · ") {
            precondition(gui.contains(tool), "esysmax tool differs: \(tool)")
        }
        for credit in About.extraCredits.values.joined() {
            let who = String(credit.prefix { $0 != "(" }).trimmingCharacters(in: .whitespaces)
            precondition(gui.contains("\"\(who)\""), "Credit differs: \(who)")
        }
        let info = Bundle(path: args.count > 3 ? args[3] : "")
        if let info {
            precondition(!About.version(info).contains("unknown"), "Packaged version missing")
        }
        print("catalog ok: \(Catalog.entries.count) entries")
    }
}
