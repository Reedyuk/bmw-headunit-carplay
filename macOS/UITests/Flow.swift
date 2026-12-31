import XCTest

final class Flow: XCTestCase {
    @MainActor func testNavigation() {
        let app = XCUIApplication()
        app.launch()
        for (index, title) in ["Overview", "Applications", "Configuration", "Diagnostics", "Tools", "Settings"].enumerated() {
            app.typeKey(String(index + 1), modifierFlags: .command)
            XCTAssertTrue(app.staticTexts["heading-" + title].waitForExistence(timeout: 2))
        }
    }
}

extension Flow {
    @MainActor func testRecovery() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        func click(_ title: String) {
            let button = app.windows.firstMatch.buttons[title].firstMatch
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

extension Flow {
    @MainActor func testFailedCheckAllowsRetry() {
        let app = XCUIApplication()
        app.launchArguments = ["--fail-first-check", "--slow-check"]
        app.launch()
        app.typeKey("4", modifierFlags: .command)
        let window = app.windows.firstMatch
        window.buttons["Run check"].click()
        XCTAssertTrue(window.staticTexts["Check failed • Try again"].firstMatch.waitForExistence(timeout: 3))
        XCTAssertFalse(window.buttons["Open Applications"].exists)
        window.buttons["Run check"].click()
        let events = window.staticTexts.matching(NSPredicate(format: "value == %@ OR label == %@", "Identifying head unit", "Identifying head unit"))
        XCTAssertTrue(events.element(boundBy: 1).waitForExistence(timeout: 2))
        XCTAssertFalse(window.buttons["Open Applications"].exists)
        XCTAssertFalse(window.buttons["Run check"].isEnabled)
        XCTAssertTrue(window.buttons["Open Applications"].waitForExistence(timeout: 6))
    }
}

extension Flow {
    @MainActor func testManualConnection() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["--simulate-enet"]
        app.launch()
        let window = app.windows.firstMatch
        window.buttons["Run check"].click()
        XCTAssertTrue(window.buttons["Open Applications"].waitForExistence(timeout: 5))
        window.buttons["Manual ENET"].click()
        XCTAssertTrue(window.staticTexts["No wired adapter available"].waitForExistence(timeout: 3))
        window.buttons["Attach test adapter"].click()
        let address = window.textFields["Target IPv4"]
        address.click()
        address.typeText("192.168.1.10")
        window.buttons["Connect"].click()
        XCTAssertTrue(window.staticTexts["Access denied"].waitForExistence(timeout: 3))
        window.buttons["Connect"].click()
        XCTAssertTrue(window.buttons["Disconnect"].waitForExistence(timeout: 3))
        window.buttons["Disconnect"].click()
        XCTAssertTrue(window.buttons["Connect"].isEnabled)
        window.buttons["Return to demo"].click()
        XCTAssertTrue(window.buttons["Run check"].waitForExistence(timeout: 3))
        XCTAssertFalse(window.buttons["Open Applications"].exists)
    }
}

extension Flow {
    @MainActor func testDetection() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["--simulate-detection"]
        app.launch()
        let window = app.windows.firstMatch
        window.buttons["Manual ENET"].click()
        let field = window.textFields["Target IPv4"]
        XCTAssertTrue(window.buttons["169.254.199.99"].waitForExistence(timeout: 3))
        XCTAssertFalse(window.buttons["Connect"].isEnabled)
        window.buttons["169.254.199.99"].click()
        XCTAssertEqual(field.value as? String, "169.254.199.99")
        window.buttons["Refresh"].click()
        XCTAssertFalse(window.buttons["Connect"].isEnabled)
        XCTAssertFalse(window.buttons["169.254.199.99"].exists)
        field.click()
        field.typeText("192.168.1.20")
        window.buttons["Refresh"].click()
        XCTAssertEqual(field.value as? String, "192.168.1.20")
        XCTAssertTrue(window.buttons["Connect"].isEnabled)
    }
}
