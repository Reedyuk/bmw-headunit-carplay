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
        click("Remove package")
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

extension Flow {
    @MainActor func testReport() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["--simulate-enet"]
        app.launch()
        let window = app.windows.firstMatch
        window.buttons["Manual ENET"].click()
        let target = window.textFields["Target IPv4"]
        target.click()
        target.typeText("token=private123")
        window.buttons["Preview report"].click()
        let preview = app.staticTexts["reportBody"].firstMatch
        XCTAssertTrue(preview.waitForExistence(timeout: 3))
        let text = try XCTUnwrap(preview.value as? String)
        XCTAssertTrue(text.contains("Disconnected"))
        XCTAssertFalse(text.contains("private123"))
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        func chooseFolder() {
            app.typeKey("g", modifierFlags: [.command, .shift])
            app.typeText(folder.path)
            app.typeKey(.return, modifierFlags: [])
        }
        let export = app.buttons["Export report…"].firstMatch
        export.click()
        XCTAssertTrue(app.buttons["Save"].firstMatch.waitForExistence(timeout: 5))
        chooseFolder()
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(app.staticTexts["Save cancelled"].firstMatch.waitForExistence(timeout: 3))
        XCTAssertTrue(try FileManager.default.contentsOfDirectory(atPath: folder.path).isEmpty)
        export.click()
        XCTAssertTrue(app.buttons["Save"].firstMatch.waitForExistence(timeout: 5))
        chooseFolder()
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(app.staticTexts["Report saved"].firstMatch.waitForExistence(timeout: 5))
        let saved = try String(contentsOf: folder.appendingPathComponent("Headunit Report.txt"), encoding: .utf8)
        XCTAssertEqual(saved, text)
    }
}

extension Flow {
    @MainActor func testReadiness() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        let window = app.windows.firstMatch
        func click(_ title: String) {
            let button = window.buttons[title].firstMatch
            XCTAssertTrue(button.waitForExistence(timeout: 4), title)
            button.click()
        }
        func assertLocked() {
            app.typeKey("2", modifierFlags: .command)
            XCTAssertTrue(window.buttons["Review connection"].waitForExistence(timeout: 3))
            XCTAssertFalse(window.buttons["Install…"].exists)
            XCTAssertFalse(window.buttons["Remove…"].exists)
            click("Review connection")
        }
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(window.staticTexts["Available"].exists)
        app.typeKey("1", modifierFlags: .command)
        click("NBT B")
        assertLocked()
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(window.staticTexts["Installed"].exists)
        XCTAssertTrue(window.buttons["Remove…"].exists)
        app.typeKey("1", modifierFlags: .command)
        click("NBT EVO")
        click("Run check")
        XCTAssertTrue(window.staticTexts["Unsupported for original NBT actions"].waitForExistence(timeout: 4))
        assertLocked()
        app.typeKey("4", modifierFlags: .command)
        click("Preview report")
        let preview = app.staticTexts["reportBody"].firstMatch
        XCTAssertTrue(preview.waitForExistence(timeout: 3))
        let text = preview.value as? String ?? ""
        XCTAssertTrue(text.contains("NBT EVO"))
        XCTAssertFalse(text.contains("CarPlay"))
        app.typeKey(.escape, modifierFlags: [])
        app.typeKey("1", modifierFlags: .command)
        click("NBT A")
        assertLocked()
    }
}

extension Flow {
    @MainActor private func buttonClicker(in window: XCUIElement) -> (String) -> Void {
        return { title in
            let button = window.buttons[title].firstMatch
            XCTAssertTrue(button.waitForExistence(timeout: 5), title)
            button.click()
        }
    }

    @MainActor func testInstallation() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        let window = app.windows.firstMatch
        let click = buttonClicker(in: window)
        click("Run check")
        click("Open Applications")
        click("Install…")
        click("Cancel")
        XCTAssertTrue(window.staticTexts["Available"].exists)
        app.typeKey("5", modifierFlags: .command)
        window.checkBoxes.firstMatch.click()
        app.typeKey("2", modifierFlags: .command)
        click("Install…")
        click("Confirm")
        click("Reconnect")
        click("Run check")
        click("Open Applications")
        click("Install…")
        click("Confirm")
        XCTAssertTrue(window.progressIndicators.firstMatch.waitForExistence(timeout: 2))
        XCTAssertFalse(window.buttons["Install…"].exists)
        XCTAssertTrue(window.staticTexts["Installation verified"].waitForExistence(timeout: 5))
        XCTAssertTrue(window.staticTexts["Installed"].exists)
    }
}

extension Flow {
    @MainActor func testUnverifiedInstallation() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["--fail-verification"]
        app.launch()
        let window = app.windows.firstMatch
        let click = buttonClicker(in: window)
        click("Run check")
        click("Open Applications")
        click("Install…")
        click("Confirm")
        XCTAssertTrue(window.staticTexts["Outcome unknown • Run a fresh check"].waitForExistence(timeout: 5))
        XCTAssertFalse(window.buttons["Remove…"].exists)
        click("Review connection")
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(window.staticTexts["Installed"].exists)
    }
}

extension Flow {
    @MainActor func testRemoval() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        let window = app.windows.firstMatch
        let click = buttonClicker(in: window)
        click("NBT B")
        click("Run check")
        click("Open Applications")
        click("Remove…")
        XCTAssertTrue(window.staticTexts["Remove CarPlay + Android Auto from NBT B?"].firstMatch.waitForExistence(timeout: 3))
        click("Cancel")
        XCTAssertTrue(window.staticTexts["Installed"].exists)
        click("Remove…")
        click("Remove package")
        XCTAssertTrue(window.staticTexts["Removal verified"].waitForExistence(timeout: 5))
        XCTAssertTrue(window.staticTexts["Available"].exists)
        XCTAssertFalse(window.buttons["Remove…"].exists)
        app.typeKey("1", modifierFlags: .command)
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(window.buttons["Install…"].exists)
    }
}

extension Flow {
    @MainActor func testRemovalStillInstalled() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["--simulate-retained-package"]
        app.launch()
        let window = app.windows.firstMatch
        let click = buttonClicker(in: window)
        click("NBT B")
        click("Run check")
        click("Open Applications")
        click("Remove…")
        click("Remove package")
        XCTAssertTrue(window.staticTexts["Removal failed • Package still installed"].waitForExistence(timeout: 5))
        XCTAssertFalse(window.buttons["Install…"].exists)
        XCTAssertFalse(window.buttons["Remove…"].exists)
        click("Review connection")
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(window.staticTexts["Installed"].exists)
    }
}

extension Flow {
    @MainActor func testEvoVariants() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        let window = app.windows.firstMatch
        let click = buttonClicker(in: window)
        func select(_ name: String) {
            app.typeKey("1", modifierFlags: .command)
            click(name)
            XCTAssertFalse(window.buttons["Open Applications"].exists)
            click("Run check")
            click("Open Applications")
        }
        select("EVO ID4")
        XCTAssertTrue(window.staticTexts["NBT Evo ID4"].exists)
        XCTAssertFalse(window.staticTexts["CarPlay Advanced Settings"].exists)
        click("Install…")
        click("Confirm")
        XCTAssertTrue(window.staticTexts["Installation verified"].waitForExistence(timeout: 5))
        select("EVO ID5")
        XCTAssertTrue(window.staticTexts["Requires working CarPlay"].firstMatch.exists)
        XCTAssertFalse(window.buttons["Install CarPlay Advanced Settings"].exists)
        XCTAssertFalse(window.buttons["Install Android Auto"].exists)
        XCTAssertFalse(window.buttons["Install HUD Plus"].exists)
        XCTAssertFalse(window.staticTexts["NBT Evo ID4"].exists)
        XCTAssertTrue(window.staticTexts["Requires factory HUD"].exists)
        app.typeKey("1", modifierFlags: .command)
        window.checkBoxes.firstMatch.click()
        XCTAssertFalse(window.buttons["Open Applications"].exists)
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(window.buttons["Install Android Auto"].exists)
        XCTAssertTrue(window.buttons["Install CarPlay Advanced Settings"].exists)
        select("EVO ID6")
        XCTAssertFalse(window.staticTexts["NBT Evo ID4"].exists)
        XCTAssertTrue(window.staticTexts["Remove CarPlay Advanced Settings first"].exists)
        XCTAssertTrue(window.staticTexts["HUD Plus"].exists)
        click("Install HUD Plus")
        click("Confirm")
        XCTAssertTrue(window.buttons["Remove HUD Plus"].waitForExistence(timeout: 5))
        click("Remove CarPlay Advanced Settings")
        click("Remove package")
        XCTAssertTrue(window.staticTexts["Removal verified"].waitForExistence(timeout: 5))
        click("Install Android Auto")
        click("Confirm")
        XCTAssertTrue(window.staticTexts["Remove Android Auto first"].waitForExistence(timeout: 5))
        select("EVO ID4")
        XCTAssertTrue(window.staticTexts["Installed"].exists)
    }
}

extension Flow {
    @MainActor func testEntryNav2() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        let window = app.windows.firstMatch
        let click = buttonClicker(in: window)
        click("EntryNav2")
        click("Run check")
        click("Open Applications")
        XCTAssertFalse(window.staticTexts["CarPlay Advanced Settings"].exists)
        let packages = ["Android Auto", "Apple CarPlay", "BoostDeck", "ShiftDeck", "Engine Fault Codes"]
        for package in packages {
            click("Install " + package)
            click("Confirm")
            XCTAssertTrue(window.buttons["Remove " + package].waitForExistence(timeout: 5))
        }
        app.typeKey("4", modifierFlags: .command)
        click("Preview report")
        let preview = app.staticTexts["reportBody"].firstMatch
        XCTAssertTrue(preview.waitForExistence(timeout: 3))
        let report = preview.value as? String ?? ""
        for package in packages { XCTAssertTrue(report.contains(package + ": Installed")) }
        app.typeKey(.escape, modifierFlags: [])
        app.typeKey("2", modifierFlags: .command)
        for package in packages {
            click("Remove " + package)
            click("Remove package")
            XCTAssertTrue(window.buttons["Install " + package].waitForExistence(timeout: 5))
        }
    }
}

extension Flow {
    @MainActor func testEntryCompatibility() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        let window = app.windows.firstMatch
        let click = buttonClicker(in: window)
        click("EntryNav2")
        click("Run check")
        XCTAssertTrue(window.buttons["Open Applications"].waitForExistence(timeout: 5))
        window.popUpButtons["Simulate failed check"].click()
        app.menuItems["BoostDeck"].firstMatch.click()
        XCTAssertFalse(window.buttons["Open Applications"].exists)
        click("Run check")
        click("Open Applications")
        XCTAssertTrue(window.staticTexts["Compatibility check failed"].exists)
        XCTAssertFalse(window.buttons["Install BoostDeck"].exists)
        XCTAssertTrue(window.buttons["Install ShiftDeck"].exists)
        XCTAssertTrue(window.buttons["Install Android Auto"].exists)
        XCTAssertFalse(window.staticTexts["HUD Plus"].exists)
        click("Install ShiftDeck")
        click("Confirm")
        XCTAssertTrue(window.buttons["Remove ShiftDeck"].waitForExistence(timeout: 5))
        func recheck(_ blocked: String) {
            app.typeKey("1", modifierFlags: .command)
            window.popUpButtons["Simulate failed check"].click()
            app.menuItems[blocked].firstMatch.click()
            click("Run check")
            click("Open Applications")
        }
        recheck("ShiftDeck")
        click("Remove ShiftDeck")
        click("Remove package")
        XCTAssertTrue(window.staticTexts["Compatibility check failed"].waitForExistence(timeout: 5))
        recheck("None")
        XCTAssertTrue(window.buttons["Install ShiftDeck"].exists)
    }
}

extension Flow {
    @MainActor func testCIC() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        app.typeKey("5", modifierFlags: .command)
        let click = buttonClicker(in: app.windows.firstMatch)
        click("CIC media demo")
        func choose(_ field: String, _ choice: String) {
            app.popUpButtons[field].firstMatch.click()
            app.menuItems[choice].firstMatch.click()
        }
        func expect(_ text: String) {
            XCTAssertTrue(app.staticTexts[text].firstMatch.waitForExistence(timeout: 3), text)
        }
        func prepare() {
            XCTAssertFalse(app.buttons["Read result"].firstMatch.isEnabled)
            click("Prepare simulated media")
            expect("Media ready • Result pending")
        }
        prepare()
        click("Read result")
        expect("CarPlay installed")
        choose("Simulated report", "Incomplete operation")
        expect("Media ready • Result pending")
        click("Read result")
        expect("Operation incomplete • Outcome unknown")
        choose("Workflow", "Update CarPlay")
        prepare()
        click("Read result")
        expect("CarPlay updated")
        choose("Workflow", "Remove CarPlay")
        prepare()
        click("Read result")
        expect("CarPlay removed")
        choose("Simulated report", "Nothing to remove")
        click("Read result")
        expect("CarPlay was already absent")
        choose("Simulated report", "Partial removal")
        click("Read result")
        expect("CarPlay was not fully removed")
        choose("Workflow", "Android Auto 1.1.2")
        prepare()
        choose("Simulated report", "Unsupported software")
        click("Read result")
        expect("Unsupported CIC software")
        choose("Workflow", "Android Auto 1.1.3")
        prepare()
        choose("Simulated report", "Missing report")
        click("Read result")
        expect("No report found • Outcome unknown")
        choose("Simulated report", "Success")
        click("Read result")
        expect("Android Auto 1.1.3 installed")
        click("Done")
        XCTAssertTrue(app.buttons["CIC media demo"].firstMatch.exists)
    }
}
