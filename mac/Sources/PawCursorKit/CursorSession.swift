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
}
