import Foundation
import XCTest
import PawCursorCore

final class UpdateIndicatorTests: XCTestCase {
    private let releasesJSON = """
    [
      {
        "tag_name": "v1.5.0",
        "prerelease": false,
        "draft": false,
        "html_url": "https://github.com/jasperxu3/paw-cursor/releases/tag/v1.5.0",
        "assets": []
      },
      {
        "tag_name": "v1.6.0",
        "prerelease": true,
        "draft": false,
        "html_url": "https://github.com/jasperxu3/paw-cursor/releases/tag/v1.6.0",
        "assets": []
      }
    ]
    """

    private func evaluate(channel: UpdateChannel) throws -> UpdateCheckResult {
        try UpdateChecker.evaluate(
            currentVersion: "1.4.0",
            channel: channel,
            releasesJSON: Data(releasesJSON.utf8)
        )
    }

    func testUpdateIconOnlyShowsWhenNewerVersionIsAvailable() throws {
        var state = UpdateIndicatorState()
        XCTAssertFalse(state.showsUpdateIcon, "初始态应隐藏更新图标")

        state.beginCheck()
        XCTAssertFalse(state.showsUpdateIcon, "检查中应隐藏更新图标")

        state.apply(try evaluate(channel: .stable))
        XCTAssertTrue(state.showsUpdateIcon, "发现新版本时应显示更新图标")
        XCTAssertEqual(state.availableUpdateVersion, "v1.5.0")

        state.beginCheck()
        XCTAssertFalse(state.showsUpdateIcon, "重新检查时应隐藏更新图标")

        state.apply(.upToDate(currentVersion: "1.5.0"))
        XCTAssertFalse(state.showsUpdateIcon, "已是最新时应隐藏更新图标")
        XCTAssertNil(state.availableUpdateVersion)

        state.beginCheck()
        state.fail()
        XCTAssertFalse(state.showsUpdateIcon, "检查失败时应隐藏更新图标")
        XCTAssertNil(state.availableUpdateVersion)
    }

    func testChangingChannelResetsUpdateVisibilityAndAllowsNewCheck() throws {
        var state = UpdateIndicatorState()
        state.apply(try evaluate(channel: .stable))
        XCTAssertTrue(state.showsUpdateIcon)
        XCTAssertEqual(state.availableUpdateVersion, "v1.5.0")

        state.resetForChannelChange()
        XCTAssertFalse(state.showsUpdateIcon, "切换通道后应清除旧更新标记")
        XCTAssertNil(state.availableUpdateVersion)

        state.beginCheck()
        state.apply(try evaluate(channel: .beta))
        XCTAssertTrue(state.showsUpdateIcon)
        XCTAssertEqual(state.availableUpdateVersion, "v1.6.0")
    }

    func testEmptyVersionNeverShowsIcon() {
        XCTAssertFalse(UpdateIndicatorState(availableUpdateVersion: "").showsUpdateIcon)
        XCTAssertFalse(UpdateIndicatorState(availableUpdateVersion: "v1.5.0", isChecking: true).showsUpdateIcon)
    }
}
