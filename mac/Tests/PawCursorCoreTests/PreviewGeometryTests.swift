import CoreGraphics
import Foundation
import ImageIO
import XCTest
import PawCursorCore

final class PreviewGeometryTests: XCTestCase {
    func testLinkPreviewComputesPositiveOpticalCenteringCompensation() throws {
        let link = try loadImage(relativePath: "art/orange/link@2x.png")
        let offset = OpticalCenterScanner.offset(for: link)
        XCTAssertTrue(offset.foundContent)
        // Canvas is 64×64; visible bbox is x 2..45, y 2..44 (top-left origin).
        XCTAssertEqual(offset.dx, -17.0 / 128.0, accuracy: 0.0001)
        XCTAssertEqual(offset.dy, -18.0 / 128.0, accuracy: 0.0001)
        XCTAssertGreaterThan(offset.compensationX, 0)
        XCTAssertGreaterThan(offset.compensationY, 0)
        XCTAssertEqual(offset.compensationX, 17.0 / 128.0, accuracy: 0.0001)
        XCTAssertEqual(offset.compensationY, 18.0 / 128.0, accuracy: 0.0001)
        XCTAssertEqual(offset.contentWidth, 43.0 / 64.0, accuracy: 0.0001)
        XCTAssertEqual(offset.contentHeight, 42.0 / 64.0, accuracy: 0.0001)
    }

    func testLinkKeepsItsRealSmallerProportionRelativeToArrow() throws {
        let link = OpticalCenterScanner.offset(for: try loadImage(relativePath: "art/orange/link@2x.png"))
        let arrow = OpticalCenterScanner.offset(for: try loadImage(relativePath: "art/orange/arrow@2x.png"))
        XCTAssertLessThan(link.contentWidth, arrow.contentWidth)
        XCTAssertLessThan(link.contentHeight, arrow.contentHeight)
        XCTAssertGreaterThan(arrow.compensationX, 0)
        XCTAssertGreaterThan(arrow.compensationY, 0)
        XCTAssertLessThan(arrow.compensationX, link.compensationX)
        XCTAssertEqual(arrow.dx, -3.0 / 128.0, accuracy: 0.0001)
        XCTAssertEqual(arrow.dy, -5.0 / 128.0, accuracy: 0.0001)
    }

    func testAlphaThresholdIgnoresNearTransparentPixelsAndEmptyImages() throws {
        // 10×10 canvas with a single 2×2 opaque block at x 6..7, y 1..2.
        let pixels = makeRGBAImage(width: 10, height: 10, opaque: CGRect(x: 6, y: 1, width: 2, height: 2), alpha: 255)
        let offset = OpticalCenterScanner.offset(for: pixels)
        XCTAssertTrue(offset.foundContent)
        XCTAssertEqual(offset.contentWidth, 0.2, accuracy: 0.0001)
        XCTAssertEqual(offset.contentHeight, 0.2, accuracy: 0.0001)
        // Centre is (7, 2) vs canvas centre (5, 5): dx = +0.2, dy = -0.3.
        XCTAssertEqual(offset.dx, 0.2, accuracy: 0.0001)
        XCTAssertEqual(offset.dy, -0.3, accuracy: 0.0001)
        XCTAssertEqual(offset.compensationX, -0.2, accuracy: 0.0001)
        XCTAssertEqual(offset.compensationY, 0.3, accuracy: 0.0001)

        let alpha8 = makeRGBAImage(width: 10, height: 10, opaque: CGRect(x: 1, y: 1, width: 4, height: 4), alpha: 8)
        XCTAssertFalse(OpticalCenterScanner.offset(for: alpha8).foundContent)
        let alpha9 = makeRGBAImage(width: 10, height: 10, opaque: CGRect(x: 1, y: 1, width: 4, height: 4), alpha: 9)
        XCTAssertTrue(OpticalCenterScanner.offset(for: alpha9).foundContent)

        let empty = makeRGBAImage(width: 8, height: 8, opaque: .zero, alpha: 0)
        XCTAssertEqual(OpticalCenterScanner.offset(for: empty), .zero)
    }

    func testUnionOffsetAcrossFramesAvoidsFirstFrameCornerBias() {
        // First frame only has a corner tip in the top-left; the rest of the
        // animation fills the opposite corner. Using frame 1 alone pushes the
        // preview far toward the bottom-right, while the union bbox centres it.
        let topLeft = makeRGBAImage(
            width: 100, height: 100,
            opaque: CGRect(x: 0, y: 0, width: 10, height: 10),
            alpha: 255
        )
        let bottomRight = makeRGBAImage(
            width: 100, height: 100,
            opaque: CGRect(x: 90, y: 90, width: 10, height: 10),
            alpha: 255
        )
        let first = OpticalCenterScanner.offset(for: topLeft)
        XCTAssertEqual(first.dx, -0.45, accuracy: 0.0001)
        XCTAssertEqual(first.dy, -0.45, accuracy: 0.0001)
        XCTAssertGreaterThan(first.compensationX, 0.4)
        XCTAssertGreaterThan(first.compensationY, 0.4)

        let union = OpticalCenterScanner.unionOffset([first, OpticalCenterScanner.offset(for: bottomRight)])
        XCTAssertTrue(union.foundContent)
        XCTAssertEqual(union.dx, 0, accuracy: 0.0001)
        XCTAssertEqual(union.dy, 0, accuracy: 0.0001)
        XCTAssertEqual(union.contentWidth, 1.0, accuracy: 0.0001)
        XCTAssertEqual(union.contentHeight, 1.0, accuracy: 0.0001)
        XCTAssertLessThan(abs(union.compensationX), abs(first.compensationX))
        XCTAssertLessThan(abs(union.compensationY), abs(first.compensationY))

        // Empty frames are ignored, and an all-empty list has no content.
        let empty = OpticalCenterScanner.offset(for: makeRGBAImage(width: 100, height: 100, opaque: .zero, alpha: 0))
        XCTAssertEqual(OpticalCenterScanner.unionOffset([.zero]).foundContent, false)
        XCTAssertEqual(OpticalCenterScanner.unionOffset([]), .zero)
        let withEmpty = OpticalCenterScanner.unionOffset([first, empty, OpticalCenterScanner.offset(for: bottomRight)])
        XCTAssertEqual(withEmpty.dx, union.dx, accuracy: 0.0001)
        XCTAssertEqual(withEmpty.dy, union.dy, accuracy: 0.0001)
    }

    func testWaitAnimationUnionOffsetIsNearZeroAndMatchesStampFrame() throws {
        var frames: [CGImage] = []
        for index in 1...24 {
            frames.append(try loadImage(relativePath: String(format: "art/orange/wait-%02d@5x.png", index)))
        }
        let frameOffsets = frames.map { OpticalCenterScanner.offset(for: $0) }
        let union = OpticalCenterScanner.unionOffset(frameOffsets)
        let fromImages = OpticalCenterScanner.offset(for: frames)
        XCTAssertTrue(union.foundContent)
        XCTAssertEqual(union.dx, fromImages.dx, accuracy: 0.0001)
        XCTAssertEqual(union.dy, fromImages.dy, accuracy: 0.0001)
        // Frame 1 is now a wrap-around overlap frame (new left entering paw +
        // previous cycle's exiting right paw), so it already spans nearly the
        // full canvas width and is horizontally centered instead of being a
        // small top-left tip.
        XCTAssertLessThan(abs(frameOffsets[0].dx), 0.02)
        XCTAssertLessThan(frameOffsets[0].dy, -0.01)
        XCTAssertGreaterThan(frameOffsets[0].contentWidth, 0.9)
        // The union offset is close to zero and near the F3 stamp frame's own centre.
        XCTAssertLessThan(abs(union.dx), 0.02)
        XCTAssertLessThan(abs(union.dy), 0.05)
        XCTAssertLessThan(abs(frameOffsets[7].dx - union.dx), 0.02)
        XCTAssertLessThan(abs(frameOffsets[7].dy - union.dy), 0.02)
    }

    private func loadImage(relativePath: String) throws -> CGImage {
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
        let url = root.appendingPathComponent(relativePath)
        let source = try XCTUnwrap(CGImageSourceCreateWithURL(url as CFURL, nil), relativePath)
        return try XCTUnwrap(CGImageSourceCreateImageAtIndex(source, 0, nil), relativePath)
    }

    private func makeRGBAImage(width: Int, height: Int, opaque: CGRect, alpha: UInt8) -> CGImage {
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        if alpha > 0 {
            for y in 0..<height {
                for x in 0..<width {
                    if opaque.contains(CGPoint(x: Double(x) + 0.5, y: Double(y) + 0.5)) {
                        let index = (y * width + x) * 4
                        bytes[index] = 255
                        bytes[index + 1] = 120
                        bytes[index + 2] = 40
                        bytes[index + 3] = alpha
                    }
                }
            }
        }
        let data = Data(bytes)
        let provider = CGDataProvider(data: data as CFData)!
        return CGImage(
            width: width,
            height: height,
            bitsPerComponent: 8,
            bitsPerPixel: 32,
            bytesPerRow: width * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
            provider: provider,
            decode: nil,
            shouldInterpolate: false,
            intent: .defaultIntent
        )!
    }
}
