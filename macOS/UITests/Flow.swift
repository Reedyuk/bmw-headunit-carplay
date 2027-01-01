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
        XCTAssertFalse(app.buttons["Preview imported report"].exists)
        XCTAssertTrue(app.staticTexts["No log loaded. A Mac report is available without a device."].exists)
        app.buttons["Preview Mac report"].click()
        let preview = app.staticTexts["reportBody"]
        XCTAssertTrue(preview.waitForExistence(timeout: 4))
        let text = preview.value as? String ?? ""
        XCTAssertTrue(text.contains("This Mac • ENET snapshot"))
        XCTAssertTrue(text.contains("Disconnected"))
        XCTAssertTrue(text.contains("No head-unit data collected"))
    }
}

extension Flow {
    @MainActor func testUnitsAndAbout() {
        let app = XCUIApplication()
        app.launch()
        app.descendants(matching: .any)["Units"].firstMatch.click()
        XCTAssertTrue(app.staticTexts["Doom"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["Not available on Mac · Installs on Windows only. No Mac installer."].firstMatch.exists)
        app.descendants(matching: .any)["About"].firstMatch.click()
        XCTAssertTrue(app.staticTexts["Mac version"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "value CONTAINS '(build'")).firstMatch.exists)
    }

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
        try (data + Data("\npassword=private-marker 192.168.1.123\n".utf8)).write(to: url)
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

        app.buttons["Preview imported report"].click()
        let preview = app.staticTexts["reportBody"]
        XCTAssertTrue(preview.waitForExistence(timeout: 4))
        let expected = "BMW Headunit Studio\nImported log • historical evidence\nNo live head-unit data collected\n\nRoot volume • \(available) KiB available"
        XCTAssertEqual(preview.value as? String, expected)
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let export = app.buttons["Export report…"].firstMatch
        export.click()
        XCTAssertTrue(app.buttons["Save"].firstMatch.waitForExistence(timeout: 5))
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(app.staticTexts["Save cancelled"].waitForExistence(timeout: 4))
        export.click()
        XCTAssertTrue(app.buttons["Save"].firstMatch.waitForExistence(timeout: 5))
        app.typeKey("g", modifierFlags: [.command, .shift])
        app.typeText(folder.path)
        app.typeKey(.return, modifierFlags: [])
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(app.staticTexts["Report saved"].waitForExistence(timeout: 5))
        let saved = try String(contentsOf: folder.appendingPathComponent("Imported Log Report.txt"), encoding: .utf8)
        XCTAssertEqual(saved, expected)
    }
}

extension Flow {
    @MainActor func testDemoLogInDarkAppearance() throws {
        continueAfterFailure = false
        let demo = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("Demo/nbt-log")
        let zip = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".zip")
        let tool = Process()
        tool.executableURL = URL(fileURLWithPath: "/usr/bin/zip")
        tool.currentDirectoryURL = demo
        tool.arguments = ["-q", "-X", zip.path, "overview.txt", "slog.txt", "knob.log", "status.txt", "capture-1.log"]
        try tool.run()
        tool.waitUntilExit()
        defer { try? FileManager.default.removeItem(at: zip) }
        let app = XCUIApplication()
        app.launchArguments = ["-AppleInterfaceStyle", "Dark"]
        app.launch()
        XCTAssertTrue(app.windows.firstMatch.waitForExistence(timeout: 5))
        app.buttons["Open log…"].click()
        XCTAssertTrue(app.buttons["Open"].firstMatch.waitForExistence(timeout: 5))
        app.typeKey("g", modifierFlags: [.command, .shift])
        app.typeText(zip.path)
        app.typeKey(.return, modifierFlags: [])
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(app.staticTexts["Root volume • 524288 KiB available"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts["USB control transfer errors • 3"].exists)
        app.descendants(matching: .any)["Units"].firstMatch.click()
        XCTAssertTrue(app.staticTexts["Doom"].waitForExistence(timeout: 5))
    }
}


extension Flow {
    @MainActor func testScriptedUnitWalkthroughThroughNormalFlow() {
        let app = XCUIApplication()
        app.launchArguments = ["--scripted-unit"]
        app.launch()
        let target = app.textFields["Target IPv4"]
        XCTAssertTrue(target.waitForExistence(timeout: 5))
        target.click()
        target.typeText("169.254.199.99")
        app.buttons["Connect"].click()
        app.descendants(matching: .any)["Device"].firstMatch.click()
        let line = app.staticTexts["deviceHeadline"]
        func headline(has text: String) {
            expectation(for: NSPredicate(format: "value CONTAINS %@", text), evaluatedWith: line)
            waitForExpectations(timeout: 15)
        }
        headline(has: "Connected")
        app.buttons["Check readiness"].click()
        headline(has: "Ready")
        app.buttons["Install or update apps"].click()
        app.descendants(matching: .any)["Diagnostics"].firstMatch.click()
        app.buttons["Disconnect"].click()
        app.descendants(matching: .any)["Device"].firstMatch.click()
        headline(has: "Interrupted")
        XCTAssertFalse(app.buttons["Remove apps"].isEnabled)
        app.descendants(matching: .any)["Diagnostics"].firstMatch.click()
        app.buttons["Connect"].click()
        app.descendants(matching: .any)["Device"].firstMatch.click()
        headline(has: "Ready")
        app.buttons["Install or update apps"].click()
        headline(has: "Installed and verified")
        app.buttons["Remove apps"].click()
        headline(has: "Removed")
    }
}

extension Flow {
    @MainActor func testDeviceTabListsActionsDisabledWithoutUnit() {
        let app = XCUIApplication()
        app.launch()
        app.descendants(matching: .any)["Device"].firstMatch.click()
        XCTAssertTrue(app.staticTexts["deviceHeadline"].waitForExistence(timeout: 5))
        for name in ["Check readiness", "Install or update apps", "Remove apps", "Restart unit", "Save unit logs"] {
            let button = app.buttons[name]
            XCTAssertTrue(button.exists, name)
            XCTAssertFalse(button.isEnabled, name)
        }
    }
}

extension Flow {
    @MainActor func testDeviceTabListsRemovableMediaReadOnly() {
        let app = XCUIApplication()
        app.launchArguments = ["--scripted-unit"]
        app.launch()
        app.descendants(matching: .any)["Device"].firstMatch.click()
        app.buttons["refreshMedia"].click()
        XCTAssertTrue(app.staticTexts["disk4 · 14.8 GB · Holds /Volumes/DEMO STICK"].waitForExistence(timeout: 10)
            || app.staticTexts.matching(NSPredicate(format: "value CONTAINS 'disk4'")).firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Erase"].exists || app.buttons["Format"].exists)
    }

    @MainActor func testDeviceTabChecksRadxaBoardAndCardReadOnly() {
        let app = XCUIApplication()
        app.launchArguments = ["--scripted-unit"]
        app.launch()
        app.descendants(matching: .any)["Radxa"].firstMatch.click()
        app.buttons["Check Radxa"].click()
        XCTAssertTrue(app.staticTexts["Enter the board's address first"].waitForExistence(timeout: 5))
        let host = app.textFields["radxaHost"]
        host.click()
        host.typeText("192.168.1.50")
        app.buttons["Check Radxa"].click()
        XCTAssertTrue(app.staticTexts["Radxa ZERO 3W at 192.168.1.50"].waitForExistence(timeout: 10))
        app.buttons["Check prepared card"].click()
        XCTAssertTrue(app.staticTexts["Ready: first boot joins \"Home\" with a password."].waitForExistence(timeout: 10))
    }

    @MainActor func testRadxaSetupSaysStartedNotReady() {
        let app = XCUIApplication()
        app.launchArguments = ["--scripted-unit"]
        app.launch()
        app.descendants(matching: .any)["Radxa"].firstMatch.click()
        app.textFields["radxaHost"].click()
        app.textFields["radxaHost"].typeText("192.168.1.50")
        app.buttons["setUpRadxa"].click()
        XCTAssertTrue(app.staticTexts["Tick the box first: setup installs software on the board and restarts it"].waitForExistence(timeout: 5))
        app.descendants(matching: .any)["confirmSetup"].firstMatch.click()
        app.buttons["setUpRadxa"].click()
        let started = app.staticTexts["setupLine0"]
        XCTAssertTrue(started.waitForExistence(timeout: 10))
        XCTAssertTrue((started.value as? String ?? "").hasPrefix("Setup started."))
        XCTAssertTrue((started.value as? String ?? "").contains("not ready yet"))
        let ready = { (0..<12).contains { app.staticTexts["radxaLine\($0)"].exists && (app.staticTexts["radxaLine\($0)"].value as? String ?? "").contains("Ready after restart") } }
        XCTAssertFalse(ready())
        app.buttons["checkRadxa"].click()
        XCTAssertTrue(app.staticTexts["radxaLine0"].waitForExistence(timeout: 10))
        XCTAssertTrue(ready())
    }

    @MainActor func testDisksNeedTheDiskNameTypedBeforeAnythingIsWritten() {
        let app = XCUIApplication()
        app.launchArguments = ["--scripted-unit"]
        app.launch()
        app.descendants(matching: .any)["Disks"].firstMatch.click()
        app.buttons["pick-disk4"].click()
        XCTAssertFalse(app.buttons["restoreStick"].isEnabled)
        let confirm = app.textFields["confirmDisk"]
        confirm.click()
        confirm.typeText("disk5")
        XCTAssertFalse(app.buttons["restoreStick"].isEnabled)
        confirm.typeKey("a", modifierFlags: .command)
        confirm.typeText("disk4")
        XCTAssertTrue(app.buttons["restoreStick"].isEnabled)
        XCTAssertFalse(app.buttons["writeCard"].isEnabled)
        app.buttons["restoreStick"].click()
        XCTAssertTrue(app.staticTexts["Restored disk4 as a normal stick."].waitForExistence(timeout: 10))
        XCTAssertFalse(app.buttons["restoreStick"].isEnabled)
    }

    @MainActor func testEveryDestinationIsReachableFromTheKeyboard() {
        let app = XCUIApplication()
        app.launchArguments = ["--scripted-unit"]
        app.launch()
        app.typeKey("3", modifierFlags: .command)
        XCTAssertTrue(app.staticTexts["Set up the bridge"].waitForExistence(timeout: 5) || app.buttons["checkRadxa"].waitForExistence(timeout: 5))
        app.typeKey("4", modifierFlags: .command)
        XCTAssertTrue(app.buttons["refreshDisks"].waitForExistence(timeout: 5))
        app.typeKey("2", modifierFlags: .command)
        XCTAssertTrue(app.buttons["refreshMedia"].waitForExistence(timeout: 5))
        app.typeKey("7", modifierFlags: .command)
        XCTAssertFalse(app.buttons["refreshMedia"].exists)
    }

    @MainActor func testAccessibilityAuditOfTheMainDestinations() throws {
        let app = XCUIApplication()
        app.launchArguments = ["--scripted-unit"]
        app.launch()
        for key in ["1", "2", "3", "4", "5", "6", "7"] {
            app.typeKey(key, modifierFlags: .command)
            try app.performAccessibilityAudit(for: [.sufficientElementDescription, .hitRegion]) { issue in
                // Ignore system chrome (hidden container groups, Touch Bar); only the app's own controls matter.
                let kind = issue.element?.elementType
                return kind == .group || kind == .touchBar || issue.element?.label == "emoji & symbols"
            }
        }
    }
}
