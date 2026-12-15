import Foundation

public struct SemanticVersion: Comparable, Equatable, Hashable, Sendable, CustomStringConvertible {
    public let major: Int
    public let minor: Int
    public let patch: Int

    public init(major: Int, minor: Int, patch: Int) {
        self.major = major
        self.minor = minor
        self.patch = patch
    }

    /// Strict `vX.Y.Z` (or `X.Y.Z` when `requiresLeadingV` is false).
    public init?(_ raw: String, requiresLeadingV: Bool = false) {
        var body = raw
        if requiresLeadingV {
            guard raw.hasPrefix("v") else { return nil }
            body.removeFirst()
        } else if raw.hasPrefix("v") || raw.hasPrefix("V") {
            body.removeFirst()
        }
        let parts = body.split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count == 3 else { return nil }
        var numbers: [Int] = []
        for part in parts {
            guard !part.isEmpty, part.allSatisfy({ $0.isASCII && $0.isNumber }) else { return nil }
            if part.count > 1, part.first == "0" { return nil }
            guard let value = Int(part) else { return nil }
            numbers.append(value)
        }
        self.init(major: numbers[0], minor: numbers[1], patch: numbers[2])
    }

    public var tagName: String { "v\(major).\(minor).\(patch)" }
    public var description: String { tagName }

    public static func < (lhs: SemanticVersion, rhs: SemanticVersion) -> Bool {
        if lhs.major != rhs.major { return lhs.major < rhs.major }
        if lhs.minor != rhs.minor { return lhs.minor < rhs.minor }
        return lhs.patch < rhs.patch
    }
}

public struct UpdateRelease: Equatable, Sendable {
    public let version: SemanticVersion
    public let tagName: String
    public let isPrerelease: Bool
    public let releaseURL: URL
    public let downloadURL: URL
    public let notes: String?

    public init(
        version: SemanticVersion,
        tagName: String,
        isPrerelease: Bool,
        releaseURL: URL,
        downloadURL: URL,
        notes: String?
    ) {
        self.version = version
        self.tagName = tagName
        self.isPrerelease = isPrerelease
        self.releaseURL = releaseURL
        self.downloadURL = downloadURL
        self.notes = notes
    }
}

public enum UpdateCheckResult: Equatable, Sendable {
    case upToDate(currentVersion: String)
    case updateAvailable(
        version: SemanticVersion,
        tagName: String,
        downloadURL: URL,
        releaseURL: URL,
        notes: String?
    )
}

public enum UpdateCheckerError: Error, LocalizedError, Equatable {
    case invalidPayload
    case invalidCurrentVersion(String)

    public var errorDescription: String? {
        switch self {
        case .invalidPayload: "无法解析 GitHub Releases 数据"
        case .invalidCurrentVersion(let value): "当前版本号无效：\(value)"
        }
    }
}

/// Pure GitHub Releases parser/comparator. Network fetching lives in the app
/// target so unit tests only ever parse local JSON fixtures.
public enum UpdateChecker {
    private struct RawAsset: Decodable {
        let name: String
        let browserDownloadURL: String

        enum CodingKeys: String, CodingKey {
            case name
            case browserDownloadURL = "browser_download_url"
        }
    }

    private struct RawRelease: Decodable {
        let tagName: String
        let prerelease: Bool
        let draft: Bool
        let htmlURL: String
        let body: String?
        let assets: [RawAsset]?

        enum CodingKeys: String, CodingKey {
            case tagName = "tag_name"
            case prerelease
            case draft
            case htmlURL = "html_url"
            case body
            case assets
        }
    }

    public static func parseReleases(from data: Data) throws -> [UpdateRelease] {
        let raw: [RawRelease]
        do {
            raw = try JSONDecoder().decode([RawRelease].self, from: data)
        } catch {
            throw UpdateCheckerError.invalidPayload
        }
        var result: [UpdateRelease] = []
        for item in raw {
            guard !item.draft else { continue }
            guard let version = SemanticVersion(item.tagName, requiresLeadingV: true) else { continue }
            guard let releaseURL = URL(string: item.htmlURL) else { continue }
            let assets = item.assets ?? []
            let preferred = assets.first { asset in
                let lower = asset.name.lowercased()
                return lower.hasSuffix(".dmg") || lower.hasSuffix(".zip")
            } ?? assets.first
            let downloadURL = preferred.flatMap { URL(string: $0.browserDownloadURL) } ?? releaseURL
            result.append(UpdateRelease(
                version: version,
                tagName: item.tagName,
                isPrerelease: item.prerelease,
                releaseURL: releaseURL,
                downloadURL: downloadURL,
                notes: item.body
            ))
        }
        return result
    }

    public static func evaluate(
        currentVersion: String,
        channel: UpdateChannel,
        releasesJSON data: Data
    ) throws -> UpdateCheckResult {
        guard let current = SemanticVersion(currentVersion) else {
            throw UpdateCheckerError.invalidCurrentVersion(currentVersion)
        }
        let releases = try parseReleases(from: data)
        let candidates = releases.filter { release in
            switch channel {
            case .stable: !release.isPrerelease
            case .beta: true
            }
        }
        let best = candidates.max { lhs, rhs in
            if lhs.version != rhs.version { return lhs.version < rhs.version }
            return lhs.isPrerelease && !rhs.isPrerelease
        }
        guard let best, best.version > current else {
            return .upToDate(currentVersion: currentVersion)
        }
        return .updateAvailable(
            version: best.version,
            tagName: best.tagName,
            downloadURL: best.downloadURL,
            releaseURL: best.releaseURL,
            notes: best.notes
        )
    }
}

/// Pure state behind the footer's update icon. The icon is only visible while a
/// newer version is known and no check is in flight; initial, checking,
/// up-to-date, and failed states all hide it.
public struct UpdateIndicatorState: Equatable, Sendable {
    public private(set) var availableUpdateVersion: String?
    public private(set) var isChecking: Bool

    public init(availableUpdateVersion: String? = nil, isChecking: Bool = false) {
        self.availableUpdateVersion = availableUpdateVersion
        self.isChecking = isChecking
    }

    public var showsUpdateIcon: Bool {
        guard !isChecking else { return false }
        guard let version = availableUpdateVersion, !version.isEmpty else { return false }
        return true
    }

    public mutating func beginCheck() {
        isChecking = true
    }

    public mutating func apply(_ result: UpdateCheckResult) {
        isChecking = false
        switch result {
        case .upToDate:
            availableUpdateVersion = nil
        case .updateAvailable(_, let tagName, _, _, _):
            availableUpdateVersion = tagName
        }
    }

    public mutating func fail() {
        isChecking = false
        availableUpdateVersion = nil
    }

    public mutating func resetForChannelChange() {
        isChecking = false
        availableUpdateVersion = nil
    }

    public mutating func cancelChecking() {
        isChecking = false
    }
}
