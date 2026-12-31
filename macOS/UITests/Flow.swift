import XCTest

final class Flow: XCTestCase {
    @MainActor func testNavigation() {
        let app = XCUIApplication()
        app.launch()
        for (index, title) in ["Overview", "Applications", "Configuration", "Diagnostics", "Tools", "Settings"].enumerated() {
            app.typeKey(String(index + 1), modifierFlags: .command)
            XCTAssertTrue(app.staticTexts["pageHeading"].waitForExistence(timeout: 2))
            XCTAssertEqual(app.staticTexts["pageHeading"].value as? String, title)
        }
    }
}

extension Flow {
    @MainActor func testRecovery() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        func click(_ title: String) {
            let button = app.buttons[title].firstMatch
            XCTAssertTrue(button.waitForExistence(timeout: 3), title)
            button.click()
        }
        click("Run check")
        click("Open Applications")
        click("Install…")
        click("Confirm")
        XCTAssertTrue(app.buttons["Remove…"].waitForExistence(timeout: 3))
        app.typeKey("5", modifierFlags: .command)
        app.checkBoxes.firstMatch.click()
        app.typeKey("2", modifierFlags: .command)
        click("Remove…")
        click("Confirm")
        click("Reconnect")
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(app.buttons["Remove…"].waitForExistence(timeout: 3))
        app.terminate()
        app.launch()
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(app.buttons["Install…"].waitForExistence(timeout: 3))
    }
}
