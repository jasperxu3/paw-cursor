import Foundation

/// Timing for looping an animated cursor (the skin's 24-frame `wait` loop) on
/// the preview stage.
public enum CursorPreviewAnimation {
    /// Frame shown `elapsed` seconds after the loop started. Frames of equal
    /// length play in order and wrap around; invalid input falls back to frame 0.
    public static func frameIndex(elapsed: TimeInterval, frameDuration: TimeInterval, frameCount: Int) -> Int {
        guard frameCount > 1, frameDuration.isFinite, frameDuration > 0,
              elapsed.isFinite, elapsed >= 0 else { return 0 }
        return Int((elapsed / frameDuration).rounded(.down)) % frameCount
    }

    /// `frameCount` and `frameDuration` of the manifest's `wait` entry, if it is a valid animation.
    public static func waitSettings(manifestData: Data) -> (frameCount: Int, frameDuration: TimeInterval)? {
        guard let root = try? JSONSerialization.jsonObject(with: manifestData) as? [String: Any],
              let cursors = root["cursors"] as? [String: Any],
              let wait = cursors["wait"] as? [String: Any],
              let count = wait["frameCount"] as? Int, count > 1,
              let duration = (wait["frameDuration"] as? NSNumber)?.doubleValue,
              duration.isFinite, duration > 0 else { return nil }
        return (count, duration)
    }
}

/// Pure lifecycle rule for the popover's decoded preview stage cache. The
/// animated `wait` loop and high-resolution preview images are only retained
/// while the popover is visible; closing it releases them and the next open
/// loads them lazily again.
public enum CursorPreviewCachePolicy {
    public enum Action: Equatable, Sendable {
        case load
        case clear
    }

    public static func action(popoverShown: Bool, hasActiveTheme: Bool) -> Action {
        popoverShown && hasActiveTheme ? .load : .clear
    }
}
