import Foundation

/// Maps paw artwork states to the WindowServer cursor identifiers macOS uses.
/// Arrow and I-beam aliases are discovered at runtime because newer macOS
/// releases added extra slots; browser aliases are kept in sync as well.
public enum CursorSystemMapping {
    public static let browserArrowAlias = "com.apple.cursor.0"
    public static let browserIBeamAlias = "com.apple.cursor.1"

    public static func names(
        for kind: CursorKind,
        arrowAliases: [String] = [],
        ibeamAliases: [String] = []
    ) -> [String] {
        switch kind {
        case .arrow:
            return orderedUnique(
                (arrowAliases.isEmpty ? ["com.apple.coregraphics.Arrow"] : arrowAliases)
                    + [browserArrowAlias]
            )
        case .link:
            return ["com.apple.cursor.13"]
        case .text:
            return orderedUnique(
                ["com.apple.coregraphics.IBeam"] + ibeamAliases + [browserIBeamAlias]
            )
        case .wait:
            return ["com.apple.cursor.4", "com.apple.coregraphics.Wait"]
        case .grabOpen:
            return ["com.apple.cursor.12"]
        case .grabClosed:
            return ["com.apple.cursor.11"]
        case .resizeEW:
            return ["com.apple.cursor.28"]
        case .resizeNS:
            return ["com.apple.cursor.32"]
        case .resizeNWSE:
            return ["com.apple.cursor.34"]
        case .resizeNESW:
            return ["com.apple.cursor.30"]
        case .notAllowed:
            return ["com.apple.cursor.3"]
        case .crosshair:
            return ["com.apple.cursor.20"]
        }
    }

    public static func allNames(
        arrowAliases: [String] = [],
        ibeamAliases: [String] = []
    ) -> [String] {
        orderedUnique(CursorKind.allCases.flatMap {
            names(for: $0, arrowAliases: arrowAliases, ibeamAliases: ibeamAliases)
        })
    }

    public static func kind(
        for name: String,
        arrowAliases: [String] = [],
        ibeamAliases: [String] = []
    ) -> CursorKind? {
        for kind in CursorKind.allCases
        where names(for: kind, arrowAliases: arrowAliases, ibeamAliases: ibeamAliases).contains(name) {
            return kind
        }
        return nil
    }

    private static func orderedUnique(_ names: [String]) -> [String] {
        var seen = Set<String>()
        return names.filter { seen.insert($0).inserted }
    }
}
