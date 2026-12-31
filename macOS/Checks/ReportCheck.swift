import Foundation

// Pipe studio-check inspect output into this check. No GUI or vehicle required.
@main enum ReportCheck {
    struct Result: Decodable { let findings: [String] }

    static func main() throws {
        let local = Report.mac(adapters: 0, status: .disconnected, readings: [])
        precondition(local.text.contains("Wired adapters: 0\nDisconnected"))
        precondition(local.text.contains("No head-unit data collected"))
        precondition(Report.imported([]) == nil)
        let input = FileHandle.standardInput.readDataToEndOfFile()
        let result = try JSONDecoder().decode(Result.self, from: input)
        guard let report = Report.imported(result.findings) else { fatalError("Missing import") }
        let expected = """
        BMW Headunit Studio
        Imported log • historical evidence
        No live head-unit data collected

        USB control transfer errors • 1
        """
        precondition(report.text == expected)
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: folder) }
        let output = folder.appendingPathComponent(report.source.filename)
        try report.save(to: output)
        let saved = try String(contentsOf: output, encoding: .utf8)
        precondition(saved == expected)
        do {
            try report.save(to: folder)
            fatalError("Expected write failure")
        } catch {}
        print("Report checks passed")
    }
}
