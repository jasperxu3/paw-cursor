import Foundation
import PawCursorCore

/// Pure decision rules for capturing the pre-theme cursor backup. Keeping this
/// free of WindowServer calls lets tests inject fake read-back states.
enum CursorBackupPolicy {
    enum Observation {
        case image(CursorImage)
        case unavailable(code: Int32)
    }

    static func decide(
        name: String,
        previous: CursorSession.Entry?,
        observation: Observation,
        missingCode: Int32?,
        placeholder: CursorImage?,
        matchesStock: (CursorImage.Signature) throws -> Bool,
        stock: () throws -> CursorImage
    ) throws -> CursorSession.Entry {
        switch observation {
        case .image(let current):
            let currentSignature = try current.signature()
            if let old = previous {
                if old.matchesTheme(currentSignature) {
                    return CursorSession.Entry(
                        before: old.before,
                        wasSystemDefault: old.wasSystemDefault,
                        theme: old.theme,
                        themeSegments: old.themeSegments
                    )
                }
                // A previous theme backup of a system cursor is sacred: if
                // the current read-back is not a stock cursor (for example a
                // different scale or an interrupted apply), never overwrite
                // the saved original with paw pixels.
                if old.hasTheme, old.wasSystemDefault,
                   try matchesStock(currentSignature) == false {
                    return old
                }
            }
            if try placeholder?.signature().matches(currentSignature) == true {
                let original = try stock()
                guard try !original.signature().matches(currentSignature) else {
                    throw WindowServerError("无法区分 \(name) 的系统图和遗留占位图，未建立备份")
                }
                return try CursorSession.Entry(
                    before: CursorImage.Backup(original), wasSystemDefault: true, theme: nil
                )
            }
            let matchesSystem = try matchesStock(currentSignature)
            return try CursorSession.Entry(
                before: CursorImage.Backup(current), wasSystemDefault: matchesSystem, theme: nil
            )
        case .unavailable(let code) where code == missingCode:
            let original = try stock()
            return try CursorSession.Entry(
                before: CursorImage.Backup(original), wasSystemDefault: true, theme: nil
            )
        case .unavailable(let code):
            throw WindowServerError("无法在换上前备份 \(name)（\(code)）")
        }
    }
}
