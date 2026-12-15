import Foundation
import XCTest
import PawCursorCore

final class UpdateCheckerTests: XCTestCase {
    private let fixture = """
    [
      {
        "tag_name": "v1.5.0",
        "prerelease": false,
        "draft": false,
        "html_url": "https://github.com/jasperxu3/paw-cursor/releases/tag/v1.5.0",
        "body": "Stable release",
        "assets": [
          {"name": "notes.txt", "browser_download_url": "https://example.com/notes.txt"},
          {"name": "PawCursor-1.5.0.zip", "browser_download_url": "https://example.com/PawCursor-1.5.0.zip"}
        ]
      },
      {
        "tag_name": "v1.6.0",
        "prerelease": true,
        "draft": false,
        "html_url": "https://github.com/jasperxu3/paw-cursor/releases/tag/v1.6.0",
        "body": "Beta release",
        "assets": [
          {"name": "PawCursor-1.6.0.dmg", "browser_download_url": "https://example.com/PawCursor-1.6.0.dmg"}
        ]
      },
      {
        "tag_name": "v9.9.9",
        "prerelease": false,
        "draft": true,
        "html_url": "https://github.com/jasperxu3/paw-cursor/releases/tag/v9.9.9",
        "body": "Draft release",
        "assets": []
      },
      {
        "tag_name": "v1.7",
        "prerelease": false,
        "draft": false,
        "html_url": "https://github.com/jasperxu3/paw-cursor/releases/tag/v1.7",
        "body": "Invalid semver",
        "assets": []
      }
    ]
    """

    func testStableChannelFiltersOutPrereleaseAndPicksDownloadAsset() throws {
        let result = try UpdateChecker.evaluate(
            currentVersion: "1.4.0",
            channel: .stable,
            releasesJSON: Data(fixture.utf8)
        )
        guard case let .updateAvailable(version, tagName, downloadURL, releaseURL, notes) = result else {
            return XCTFail("应发现稳定版新版本，实际：\(result)")
        }
        XCTAssertEqual(version, SemanticVersion(major: 1, minor: 5, patch: 0))
        XCTAssertEqual(tagName, "v1.5.0")
        XCTAssertEqual(downloadURL.absoluteString, "https://example.com/PawCursor-1.5.0.zip")
        XCTAssertEqual(releaseURL.absoluteString, "https://github.com/jasperxu3/paw-cursor/releases/tag/v1.5.0")
        XCTAssertEqual(notes, "Stable release")
    }

    func testBetaChannelIncludesPrereleaseAndPrefersDmg() throws {
        let result = try UpdateChecker.evaluate(
            currentVersion: "1.4.0",
            channel: .beta,
            releasesJSON: Data(fixture.utf8)
        )
        guard case let .updateAvailable(version, tagName, downloadURL, _, _) = result else {
            return XCTFail("应发现测试版新版本，实际：\(result)")
        }
        XCTAssertEqual(version, SemanticVersion(major: 1, minor: 6, patch: 0))
        XCTAssertEqual(tagName, "v1.6.0")
        XCTAssertEqual(downloadURL.absoluteString, "https://example.com/PawCursor-1.6.0.dmg")
    }

    func testUpToDateAndNoAssetsFallbackToReleasePage() throws {
        let upToDate = try UpdateChecker.evaluate(
            currentVersion: "v1.5.0",
            channel: .stable,
            releasesJSON: Data(fixture.utf8)
        )
        XCTAssertEqual(upToDate, .upToDate(currentVersion: "v1.5.0"))

        let fallbackJSON = """
        [{
          "tag_name": "v2.0.0", "prerelease": false, "draft": false,
          "html_url": "https://github.com/jasperxu3/paw-cursor/releases/tag/v2.0.0",
          "assets": []
        }]
        """
        let available = try UpdateChecker.evaluate(
            currentVersion: "1.4.0",
            channel: .stable,
            releasesJSON: Data(fallbackJSON.utf8)
        )
        guard case let .updateAvailable(_, _, downloadURL, releaseURL, _) = available else {
            return XCTFail("应发现 v2.0.0")
        }
        XCTAssertEqual(downloadURL, releaseURL)
        XCTAssertEqual(downloadURL.absoluteString, "https://github.com/jasperxu3/paw-cursor/releases/tag/v2.0.0")
    }

    func testStrictSemanticVersionComparisonAndParsing() throws {
        XCTAssertTrue(try XCTUnwrap(SemanticVersion("v1.10.0")) > XCTUnwrap(SemanticVersion("v1.9.9")))
        XCTAssertTrue(try XCTUnwrap(SemanticVersion("1.4.0")) < XCTUnwrap(SemanticVersion("1.4.1")))
        XCTAssertNil(SemanticVersion("v1.7", requiresLeadingV: true))
        XCTAssertNil(SemanticVersion("1.4.0", requiresLeadingV: true))
        XCTAssertNil(SemanticVersion("V1.4.0", requiresLeadingV: true))
        XCTAssertNil(SemanticVersion("v1.2.3.4"))
        XCTAssertNil(SemanticVersion("v1.2.3-beta"))
        XCTAssertNil(SemanticVersion("v01.2.3"))
        XCTAssertNil(SemanticVersion("v1.2.x"))
        XCTAssertNotNil(SemanticVersion("1.4.0"))

        let newerJSON = """
        [
          {"tag_name": "v1.9.9", "prerelease": false, "draft": false, "html_url": "https://example.com/old", "assets": []},
          {"tag_name": "v1.10.0", "prerelease": false, "draft": false, "html_url": "https://example.com/new", "assets": []}
        ]
        """
        let result = try UpdateChecker.evaluate(
            currentVersion: "1.4.0", channel: .stable, releasesJSON: Data(newerJSON.utf8)
        )
        guard case let .updateAvailable(version, _, _, _, _) = result else {
            return XCTFail("应选择 v1.10.0")
        }
        XCTAssertEqual(version, SemanticVersion(major: 1, minor: 10, patch: 0))
    }

    func testInvalidPayloadAndCurrentVersionThrow() {
        XCTAssertThrowsError(try UpdateChecker.evaluate(
            currentVersion: "1.4.0", channel: .stable, releasesJSON: Data("not json".utf8)
        )) { error in
            XCTAssertEqual(error as? UpdateCheckerError, .invalidPayload)
        }
        XCTAssertThrowsError(try UpdateChecker.evaluate(
            currentVersion: "1.4", channel: .stable, releasesJSON: Data("[]".utf8)
        )) { error in
            XCTAssertEqual(error as? UpdateCheckerError, .invalidCurrentVersion("1.4"))
        }
        let latest = try? UpdateChecker.evaluate(
            currentVersion: "1.4.0", channel: .beta, releasesJSON: Data("[]".utf8)
        )
        XCTAssertEqual(latest, .upToDate(currentVersion: "1.4.0"))
    }
}
