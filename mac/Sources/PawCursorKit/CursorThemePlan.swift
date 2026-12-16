import CoreGraphics
import Foundation
import PawCursorCore

/// One system cursor slot resolved from a theme. Pure WindowServer metadata:
/// building and matching plans never talks to SkyLight.
struct CursorSlotPlan {
    let kind: CursorKind
    let image: CursorImage
}

struct CursorThemePlan {
    let orderedNames: [String]
    let slots: [String: CursorSlotPlan]

    init(
        theme: CursorTheme,
        scale: Double = CursorScale.defaultScale,
        includeFallbacks: Bool = true,
        namesForKind: (CursorKind) -> [String]
    ) {
        var slots: [String: CursorSlotPlan] = [:]
        var orderedNames: [String] = []
        var seen = Set<String>()
        var appearances: [CursorKind: CursorImage] = [:]
        let size = CursorScale.scaledSize(for: scale)
        for kind in CursorKind.allCases {
            let artwork: CursorArtwork?
            if includeFallbacks {
                artwork = theme.artwork(for: kind)
            } else {
                artwork = theme.cursors.first(where: { $0.kind == kind })
            }
            guard let artwork else { continue }
            let image: CursorImage
            if let cached = appearances[artwork.kind] {
                image = cached
            } else {
                image = CursorImage(
                    size: size,
                    hotSpot: CursorScale.scaledHotSpot(artwork.hotSpot, scale: scale),
                    frames: artwork.frameCount,
                    duration: artwork.frameDuration,
                    images: artwork.representations
                )
                appearances[artwork.kind] = image
            }
            let plan = CursorSlotPlan(kind: artwork.kind, image: image)
            for name in namesForKind(kind) {
                slots[name] = plan
                if seen.insert(name).inserted {
                    orderedNames.append(name)
                }
            }
        }
        self.orderedNames = orderedNames
        self.slots = slots
    }

    func slot(for name: String) -> CursorSlotPlan? {
        slots[name]
    }
}

/// Lazily computes and caches the signature for each artwork kind.
struct CursorSlotSignatureCache {
    private var cache: [CursorKind: CursorImage.Signature] = [:]

    mutating func signature(for slot: CursorSlotPlan) throws -> CursorImage.Signature {
        if let cached = cache[slot.kind] {
            return cached
        }
        let computed = try slot.image.signature()
        cache[slot.kind] = computed
        return computed
    }
}

/// Pure matching seam for `isApplied`: quick metadata check first, then a
/// lazy per-kind signature comparison against the registered cursor.
enum CursorSlotMatcher {
    static func quickMetaMatches(observed: CursorImage, slot: CursorSlotPlan) -> Bool {
        let expected = slot.image
        return abs(observed.size.width - expected.size.width) <= 1e-3 &&
            abs(observed.size.height - expected.size.height) <= 1e-3 &&
            abs(observed.hotSpot.x - expected.hotSpot.x) <= 1e-3 &&
            abs(observed.hotSpot.y - expected.hotSpot.y) <= 1e-3 &&
            observed.frames == expected.frames
    }

    static func matches(
        observed: CursorImage,
        slot: CursorSlotPlan,
        cache: inout CursorSlotSignatureCache
    ) throws -> Bool {
        guard quickMetaMatches(observed: observed, slot: slot) else { return false }
        let actual = try observed.signature()
        let expected = try cache.signature(for: slot)
        return expected.matches(actual)
    }
}
