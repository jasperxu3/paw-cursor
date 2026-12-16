import Foundation
import PawCursorCore

struct CursorSession: Codable {
    struct Entry: Codable {
        let before: CursorImage.Backup
        let wasSystemDefault: Bool
        let theme: CursorImage.Signature?
        /// All registration segments of a segmented theme. Optional so older
        /// cursor-session.plist files without this key still decode.
        let themeSegments: [CursorImage.Signature]?

        init(
            before: CursorImage.Backup,
            wasSystemDefault: Bool,
            theme: CursorImage.Signature?,
            themeSegments: [CursorImage.Signature]? = nil
        ) {
            self.before = before
            self.wasSystemDefault = wasSystemDefault
            self.theme = theme
            self.themeSegments = themeSegments
        }

        var hasTheme: Bool {
            theme != nil || !(themeSegments?.isEmpty ?? true)
        }

        var allThemeSignatures: [CursorImage.Signature] {
            var signatures: [CursorImage.Signature] = []
            if let theme { signatures.append(theme) }
            if let themeSegments { signatures.append(contentsOf: themeSegments) }
            return signatures
        }

        func matchesTheme(_ signature: CursorImage.Signature) -> Bool {
            allThemeSignatures.contains { $0.matches(signature) }
        }

        /// Segment index matching a previously committed signature, preferring
        /// the ordered segment list so rotation can resume at the right frame
        /// group even after a scale-tier change.
        func matchedThemeSegmentIndex(_ signature: CursorImage.Signature) -> Int? {
            if let themeSegments,
               let index = themeSegments.firstIndex(where: { $0.matches(signature) }) {
                return index
            }
            if let theme, theme.matches(signature) {
                return 0
            }
            return nil
        }

        func committing(
            theme newTheme: CursorImage.Signature,
            themeSegments newSegments: [CursorImage.Signature]? = nil
        ) -> Entry {
            Entry(
                before: before,
                wasSystemDefault: wasSystemDefault,
                theme: newTheme,
                themeSegments: newSegments
            )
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
        return session.entries.values.contains { $0.hasTheme }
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
