import Foundation

enum Suggestions {
    // Match only the two documented defaults. Never use a gateway as a unit.
    static let defaults = ["169.254.199.99", "169.254.1.0"]

    static func cached(on adapter: String) async throws -> [String] {
        var matches: [String] = []
        for address in defaults {
            try Task.checkCancellation()
            let query = Process()
            let output = Pipe()
            query.executableURL = URL(fileURLWithPath: "/usr/sbin/arp")
            query.arguments = ["-n", address]
            query.standardOutput = output
            query.standardError = FileHandle.nullDevice
            try query.run()
            let data = output.fileHandleForReading.readDataToEndOfFile()
            query.waitUntilExit()
            let rows = String(decoding: data, as: UTF8.self)
            if rows.contains("no entry") { continue }
            guard query.terminationStatus == 0 else { throw CocoaError(.fileReadUnknown) }
            if matchesCache(rows, address: address, adapter: adapter) {
                matches.append(address)
            }
        }
        return matches
    }

    static func matchesCache(_ rows: String, address: String, adapter: String) -> Bool {
        rows.split(separator: "\n").contains { row in
            let fields = row.split(separator: " ")
            return fields.count >= 6 && fields[1] == "(" + address + ")" && fields[2] == "at"
                && fields[3].split(separator: ":").count == 6
                && fields[4] == "on" && fields[5] == adapter
        }
    }
}
