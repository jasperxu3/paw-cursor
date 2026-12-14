import Foundation

/// Maps paw artwork states to the WindowServer cursor identifiers macOS uses.
/// Arrow and I-beam aliases are discovered at runtime because newer macOS
/// releases added extra slots; browser aliases and the full 54-slot macOS
/// table are kept in sync as well. The hidden Empty cursor is never touched.
public enum CursorSystemMapping {
    public static let hiddenIdentifier = "com.apple.coregraphics.Empty"
    public static let browserArrowAlias = "com.apple.cursor.0"
    public static let browserIBeamAlias = "com.apple.cursor.1"
    public static let arrowContextMenuIdentifier = "com.apple.coregraphics.ArrowCtx"

    public static func names(
        for kind: CursorKind,
        arrowAliases: [String] = [],
        ibeamAliases: [String] = []
    ) -> [String] {
        switch kind {
        case .arrow:
            let requested = (arrowAliases.isEmpty
                ? ["com.apple.coregraphics.Arrow"]
                : arrowAliases)
                .filter { $0 != arrowContextMenuIdentifier && $0 != hiddenIdentifier }
            return orderedUnique(
                (requested.isEmpty ? ["com.apple.coregraphics.Arrow"] : requested)
                    + [browserArrowAlias, "com.apple.cursor.6"]
            )
        case .link:
            return ["com.apple.cursor.13"]
        case .text:
            let requested = ibeamAliases.filter { $0 != hiddenIdentifier }
            return orderedUnique(
                ["com.apple.coregraphics.IBeam"] + requested + [browserIBeamAlias]
            )
        case .wait:
            return [
                "com.apple.cursor.4", "com.apple.coregraphics.Wait",
                "com.apple.cursor.14", "com.apple.cursor.15", "com.apple.cursor.16"
            ]
        case .grabOpen:
            return [
                "com.apple.cursor.12", "com.apple.cursor.39",
                "com.apple.coregraphics.Move"
            ]
        case .grabClosed:
            return ["com.apple.cursor.11"]
        case .resizeEW:
            return [
                "com.apple.cursor.28", "com.apple.cursor.19", "com.apple.cursor.17",
                "com.apple.cursor.18", "com.apple.cursor.27", "com.apple.cursor.38"
            ]
        case .resizeNS:
            return [
                "com.apple.cursor.32", "com.apple.cursor.23", "com.apple.cursor.21",
                "com.apple.cursor.22", "com.apple.cursor.31", "com.apple.cursor.36"
            ]
        case .resizeNWSE:
            return [
                "com.apple.cursor.34", "com.apple.cursor.33", "com.apple.cursor.35"
            ]
        case .resizeNESW:
            return [
                "com.apple.cursor.30", "com.apple.cursor.29", "com.apple.cursor.37"
            ]
        case .notAllowed:
            return ["com.apple.cursor.3"]
        case .crosshair:
            return ["com.apple.cursor.20", "com.apple.cursor.41"]
        case .copy:
            return ["com.apple.cursor.5", "com.apple.coregraphics.Copy"]
        case .makeAlias:
            return ["com.apple.cursor.2", "com.apple.coregraphics.Alias"]
        case .contextMenu:
            return ["com.apple.cursor.24", arrowContextMenuIdentifier]
        case .help:
            return ["com.apple.cursor.40"]
        case .zoomIn:
            return ["com.apple.cursor.42"]
        case .zoomOut:
            return ["com.apple.cursor.43"]
        case .textVertical:
            return ["com.apple.cursor.26"]
        case .screenshotSelection:
            return ["com.apple.cursor.7", "com.apple.cursor.8"]
        case .screenshotWindow:
            return ["com.apple.cursor.9", "com.apple.cursor.10"]
        case .poof:
            return ["com.apple.cursor.25"]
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
