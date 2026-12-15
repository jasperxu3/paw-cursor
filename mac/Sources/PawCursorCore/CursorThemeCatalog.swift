import Foundation

/// Discovers built-in and user paw themes from folders compatible with the
/// `art/<name>/` layout (`paw.json` plus PNGs).
public enum CursorThemeCatalog {
    /// Preferred display/packaging order for the eight built-in paws.
    public static let recommendedBuiltInOrder = [
        "orange", "black", "calico", "tuxedo", "blue-white",
        "white", "silver-tabby", "siamese"
    ]

    public struct Entry: Equatable, Sendable {
        public let id: String
        public let name: String
        public let directory: URL
        public let isBuiltIn: Bool

        public init(id: String, name: String, directory: URL, isBuiltIn: Bool) {
            self.id = id
            self.name = name
            self.directory = directory
            self.isBuiltIn = isBuiltIn
        }

        /// Fallback order for locating the single arrow preview image without
        /// decoding the full theme or its @5x/@10x artwork.
        public static let previewFileNames = [
            "arrow@2x.png", "arrow-01@2x.png",
            "arrow@1x.png", "arrow-01@1x.png",
            "arrow@5x.png", "arrow-01@5x.png",
            "arrow@10x.png", "arrow-01@10x.png"
        ]

        public func previewImageURL(fileManager: FileManager = .default) -> URL? {
            for name in Self.previewFileNames {
                let url = directory.appendingPathComponent(name, isDirectory: false)
                if fileManager.fileExists(atPath: url.path) { return url }
            }
            return nil
        }
    }

    private struct ManifestHeader: Decodable {
        let name: String
    }

    public static func discover(
        builtInDirectories: [URL],
        userDirectory: URL,
        fileManager: FileManager = .default
    ) -> [Entry] {
        var builtInCandidates: [(index: Int, entry: Entry)] = []
        var seenIDs = Set<String>()
        for (index, directory) in builtInDirectories.enumerated() {
            let id = "builtin:\(directory.lastPathComponent)"
            guard seenIDs.insert(id).inserted,
                  let entry = loadEntry(directory, id: id, isBuiltIn: true) else { continue }
            builtInCandidates.append((index, entry))
        }
        let builtInEntries = builtInCandidates.sorted { lhs, rhs in
            let lhsRank = builtInRank(for: lhs.entry.directory)
            let rhsRank = builtInRank(for: rhs.entry.directory)
            if lhsRank != rhsRank { return lhsRank < rhsRank }
            return lhs.index < rhs.index
        }.map(\.entry)

        var userEntries: [Entry] = []
        if let entry = loadEntry(userDirectory, id: "user:default", isBuiltIn: false) {
            userEntries.append(entry)
        }
        let children = (try? fileManager.contentsOfDirectory(
            at: userDirectory,
            includingPropertiesForKeys: [.isDirectoryKey],
            options: [.skipsHiddenFiles]
        )) ?? []
        for child in children {
            let isDirectory = (try? child.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) ?? false
            guard isDirectory else { continue }
            let id = "user:\(child.lastPathComponent)"
            guard let entry = loadEntry(child, id: id, isBuiltIn: false) else { continue }
            guard seenIDs.insert(id).inserted else { continue }
            userEntries.append(entry)
        }
        userEntries.sort {
            let order = $0.name.localizedStandardCompare($1.name)
            return order == .orderedSame ? $0.id < $1.id : order == .orderedAscending
        }
        return builtInEntries + userEntries
    }

    /// Keeps the recommended built-in paws in friendly order even if a caller
    /// passes bundle directories in filesystem order. Unknown built-ins keep
    /// their relative input order after the known ones.
    private static func builtInRank(for directory: URL) -> Int {
        var name = directory.lastPathComponent
        if name.hasSuffix(".cape") { name = String(name.dropLast(5)) }
        return recommendedBuiltInOrder.firstIndex(of: name) ?? recommendedBuiltInOrder.count
    }

    private static func loadEntry(_ directory: URL, id: String, isBuiltIn: Bool) -> Entry? {
        let manifestURL = directory.appendingPathComponent("paw.json", isDirectory: false)
        guard let data = try? Data(contentsOf: manifestURL),
              let header = try? JSONDecoder().decode(ManifestHeader.self, from: data) else {
            return nil
        }
        let name = header.name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else { return nil }
        return Entry(id: id, name: name, directory: directory, isBuiltIn: isBuiltIn)
    }
}
