import Foundation
import PawCursorCore

struct CursorSession: Codable {
    struct Entry: Codable {
        let before: CursorImage.Backup
        let wasSystemDefault: Bool
        let theme: CursorImage.Signature?

        func committing(theme newTheme: CursorImage.Signature) -> Entry {
            Entry(before: before, wasSystemDefault: wasSystemDefault, theme: newTheme)
        }
    }

    let entries: [String: Entry]

    // The command line keeps its repository-local recovery file; the menu bar
    // app supplies an Application Support URL instead.
    static let defaultURL = URL(fileURLWithPath: ".run/mac-spike/cursor-session.plist")

    static func load(from url: URL) throws -> CursorSession? {
        try CursorSessionStore.load(Self.self, from: url)
    }

    func save(to url: URL) throws {
        try CursorSessionStore.save(self, to: url)
    }

    static func hasActiveSession(at url: URL) -> Bool {
        guard let session = try? load(from: url) else { return false }
        return session.entries.values.contains { $0.theme != nil }
    }

    /// Removes the session record after every restored cursor passed read-back
    /// verification, so no stale theme signature looks like an active session.
    static func clearActiveSession(at url: URL) throws {
        guard FileManager.default.fileExists(atPath: url.path) else { return }
        do {
            try FileManager.default.removeItem(at: url)
        } catch let error as CocoaError where error.code == .fileNoSuchFile {
            return
        }
    }
}
