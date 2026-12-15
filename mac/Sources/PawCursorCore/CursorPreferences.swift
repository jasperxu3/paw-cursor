import Foundation

/// Persists lightweight app preferences. Keys are checked for presence before
/// reading primitive defaults so a first launch never becomes 0.5x / false.
public final class CursorPreferences {
    private enum Key {
        static let selectedThemeID = "selectedThemeID"
        static let cursorScale = "cursorScale"
        static let keepCursorOnQuit = "keepCursorOnQuit"
    }

    private let defaults: UserDefaults

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    public var selectedThemeID: String? {
        get { defaults.string(forKey: Key.selectedThemeID) }
        set {
            if let newValue {
                defaults.set(newValue, forKey: Key.selectedThemeID)
            } else {
                defaults.removeObject(forKey: Key.selectedThemeID)
            }
        }
    }

    public var cursorScale: Double {
        get {
            guard let stored = defaults.object(forKey: Key.cursorScale) else {
                return CursorScale.defaultScale
            }
            guard let number = stored as? NSNumber else {
                return CursorScale.defaultScale
            }
            return CursorScale.clamped(number.doubleValue)
        }
        set {
            defaults.set(CursorScale.clamped(newValue), forKey: Key.cursorScale)
        }
    }

    public var keepCursorOnQuit: Bool {
        get {
            guard let stored = defaults.object(forKey: Key.keepCursorOnQuit) else {
                return true
            }
            if let value = stored as? Bool { return value }
            if let number = stored as? NSNumber { return number.boolValue }
            return true
        }
        set {
            defaults.set(newValue, forKey: Key.keepCursorOnQuit)
        }
    }
}
