import XCTest

final class Flow: XCTestCase {
    @MainActor func testLiveDiagnostics() {
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.windows.firstMatch.waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["IPv4 active on this Mac"].waitForExistence(timeout: 6))
        XCTAssertFalse(app.buttons["Install"].exists)
        app.buttons["Check again"].click()
        XCTAssertTrue(app.staticTexts["IPv4 active on this Mac"].waitForExistence(timeout: 6))
        app.buttons["Preview report"].click()
        XCTAssertTrue(app.staticTexts["reportBody"].waitForExistence(timeout: 4))
    }
}

extension Flow {
    @MainActor func testOpenActualDiskReport() throws {
        continueAfterFailure = false
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".txt")
        let df = Process()
        df.executableURL = URL(fileURLWithPath: "/bin/df")
        df.arguments = ["-k", "/"]
        let output = Pipe()
        df.standardOutput = output
        try df.run()
        let data = output.fileHandleForReading.readDataToEndOfFile()
        df.waitUntilExit()
        try data.write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        let available = String(decoding: data, as: UTF8.self).split(separator: "\n")[1].split(separator: " ")[3]
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.windows.firstMatch.waitForExistence(timeout: 5))
        app.buttons["Open log…"].click()
        XCTAssertTrue(app.buttons["Open"].firstMatch.waitForExistence(timeout: 5))
        app.typeKey("g", modifierFlags: [.command, .shift])
        app.typeText(url.path)
        app.typeKey(.return, modifierFlags: [])
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(app.staticTexts["Root volume • \(available) KiB available"].waitForExistence(timeout: 6))
    }
}
