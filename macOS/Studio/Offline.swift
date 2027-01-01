import Foundation
import CryptoKit

/// Read-only check of a user-chosen folder against the packages the Windows `prefetch` verb caches.
/// Checks/outcomes.sh compares this table with the Windows source.
enum Offline {
    struct Package: Identifiable {
        let file, sha256, name: String
        var id: String { file }
    }

    static let packages: [Package] = [
        .init(file: "NBT-AndroidAuto-Installer-2026.12.25.154-0d6c4616-python.zip", sha256: "f8a397a5ad32abea1086c9c0bcce84035cc0093f1bfc6d5bfe4f18593c0bb464", name: "NBT CarPlay + Android Auto"),
        .init(file: "nbtevo-carplay-advanced.zip", sha256: "3089b0a1e01ea14cfd2c3a678832042264180eac784efb360662fa062adcfd6c", name: "NBT EVO CarPlay Advanced Settings"),
        .init(file: "com.github.sq00ky.android-auto-1.9.134.nbtpkg", sha256: "7d3238d7ca7259cd8eaf420bfd44aba3d7dd672e8796ffd3329f089b3a8ed84e", name: "NBT EVO Android Auto"),
        .init(file: "entrynav2-android-auto-1.1.0-armhf.tar", sha256: "9711337d4fc6f60d81ceabf694b79ee559fe421959bcdba47de6998c62ce0145", name: "EntryNav2 Android Auto"),
        .init(file: "entrynav2-carplay-v0.4.4-armhf.tar.gz", sha256: "a82662b777af00682a9912d22e48c567a1db75ce0b66bbfc11ff9b1b59e24041", name: "EntryNav2 Apple CarPlay"),
        .init(file: "boostdeck-0.1.3-armhf.tar", sha256: "2ec83aee45b2cb3d9ff54dab8d1ee95d5c62437af543d1743992665509c39699", name: "BoostDeck"),
        .init(file: "shiftdeck-0.1.3-armhf.tar", sha256: "eac5a47863a99928235caa6b46c1e67257b3447e9d471e016b173e40e85f49d1", name: "ShiftDeck"),
        .init(file: "engine-codes-0.1.3-armhf.tar", sha256: "ac4aae694b3aab983de040c106060de8e360acabe941580c102aee015b8c768a", name: "Engine Fault Codes"),
    ]

    enum State: Equatable {
        case missing, invalid, verified
        var label: String {
            switch self {
            case .missing: "Missing"
            case .invalid: "Invalid · checksum differs"
            case .verified: "Verified"
            }
        }
    }

    enum Summary: Equatable {
        case empty, incomplete(verified: Int, total: Int), complete
        var label: String {
            switch self {
            case .empty: "No packages found. Nothing is ready for offline use."
            case .incomplete(let verified, let total): "\(verified) of \(total) packages verified. The set is incomplete."
            case .complete: "All packages verified. Only the cached files were checked, not any head unit."
            }
        }
    }

    /// `found` maps file names to the sha256 of their content. An absent name is missing.
    static func evaluate(found: [String: String]) -> [(Package, State)] {
        packages.map { package in
            guard let hash = found[package.file] else { return (package, .missing) }
            return (package, hash == package.sha256 ? .verified : .invalid)
        }
    }

    static func summary(_ results: [(Package, State)]) -> Summary {
        let verified = results.filter { $0.1 == .verified }.count
        if verified == results.count { return .complete }
        if results.allSatisfy({ $0.1 == .missing }) { return .empty }
        return .incomplete(verified: verified, total: results.count)
    }

    /// Hashes only the expected file names, streamed so large files stay out of memory.
    static func scan(folder: URL) throws -> [(Package, State)] {
        _ = try FileManager.default.contentsOfDirectory(atPath: folder.path)
        var found: [String: String] = [:]
        for package in packages {
            let url = folder.appendingPathComponent(package.file)
            guard let input = try? FileHandle(forReadingFrom: url) else { continue }
            defer { try? input.close() }
            var hasher = SHA256()
            while let chunk = try input.read(upToCount: 1 << 20), !chunk.isEmpty { hasher.update(data: chunk) }
            found[package.file] = hasher.finalize().map { String(format: "%02x", $0) }.joined()
        }
        return evaluate(found: found)
    }
}
