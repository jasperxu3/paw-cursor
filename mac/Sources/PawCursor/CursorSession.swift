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

    // Keep the recovery file with the write-enabled task rather than requiring
    // access to a user-wide settings directory.
    static let url = URL(fileURLWithPath: ".run/mac-spike/cursor-session.plist")

    static func load() throws -> CursorSession? {
        try CursorSessionStore.load(Self.self, from: url)
    }

    func save() throws {
        try CursorSessionStore.save(self, to: Self.url)
    }
}
