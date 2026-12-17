import Foundation

/// Persists lightweight app preferences. Keys are checked for presence before
/// reading primitive defaults so a first launch never becomes 0.5x / false.
public final class CursorPreferences {
    private enum Key {
        static let selectedThemeID = "selectedThemeID"
        static let cursorScale = "cursorScale"
        static let keepCursorOnQuit = "keepCursorOnQuit"
        static let appearanceMode = "appearanceMode"
        static let language = "language"
        static let updateChannel = "updateChannel"
    }

    private let defaults: UserDefaults
    private let defaultLanguage: AppLanguage

    public init(
        defaults: UserDefaults = .standard,
        defaultLanguage: AppLanguage = AppLanguage.systemDefault()
    ) {
        self.defaults = defaults
        self.defaultLanguage = defaultLanguage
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

    public var appearanceMode: AppearanceMode {
        get {
            guard let raw = defaults.string(forKey: Key.appearanceMode),
                  let mode = AppearanceMode(rawValue: raw) else {
                return .light
            }
            return mode
        }
        set {
            defaults.set(newValue.rawValue, forKey: Key.appearanceMode)
        }
    }

    public var language: AppLanguage {
        get {
            guard let raw = defaults.string(forKey: Key.language),
                  let value = AppLanguage(rawValue: raw) else {
                return defaultLanguage
            }
            return value
        }
        set {
            defaults.set(newValue.rawValue, forKey: Key.language)
        }
    }

    public var updateChannel: UpdateChannel {
        get {
            guard let raw = defaults.string(forKey: Key.updateChannel),
                  let channel = UpdateChannel(rawValue: raw) else {
                return .stable
            }
            return channel
        }
        set {
            defaults.set(newValue.rawValue, forKey: Key.updateChannel)
        }
    }
}
