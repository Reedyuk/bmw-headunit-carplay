import Foundation

/// Unit actions the Windows app offers. The Mac sends no commands, so they are never enabled;
/// the reason shown depends on whether a real connection exists.
enum DeviceActions {
    static let names = ["Check readiness", "Install or update apps", "Remove apps", "Restart unit", "Save unit logs"]

    static func headline(for status: LinkStatus) -> String {
        switch status {
        case .connected: "TCP connection open. Unit identity and software version are unverified."
        case .connecting: "Connecting…"
        case .disconnected: "No unit connected. Connect on the Diagnostics tab."
        default: "No unit connected (\(status.rawValue))."
        }
    }

    static func reason(for status: LinkStatus) -> String {
        status == .connected
            ? "Not available on Mac · a TCP connection cannot identify the unit and this app sends no commands"
            : "Not available on Mac · connect a unit first; this app sends no commands even when connected"
    }
}
