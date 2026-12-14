import AppKit
import Darwin
import PawCursorCore

// Registration ABI and arrow alias approach reference kgoh's MIT-licensed capeapply:
// https://github.com/tonsky/macos-cursors-comic-book/blob/main/launchagent/capeapply.m
// Readback ABI reference: https://github.com/NUIKit/CGSInternal/blob/master/CGSCursor.h
@MainActor
public final class WindowServer {
    private typealias MainConnection = @convention(c) () -> Int32
    private typealias CursorName = @convention(c) (Int32) -> UnsafePointer<CChar>?
    private typealias Register = @convention(c) (
        Int32, UnsafePointer<CChar>, Bool, Bool, CGSize, CGPoint, Int, CGFloat,
        CFArray, UnsafeMutablePointer<Int32>
    ) -> Int32
    private typealias CopyImages = @convention(c) (
        Int32, UnsafePointer<CChar>, UnsafeMutablePointer<CGSize>, UnsafeMutablePointer<CGPoint>,
        UnsafeMutablePointer<Int>, UnsafeMutablePointer<CGFloat>, UnsafeMutablePointer<Unmanaged<CFArray>?>
    ) -> Int32
    private typealias DockOverride = @convention(c) (Int32, Bool) -> Void

    private enum Lookup {
        case image(CursorImage)
        case unavailable(Int32)
    }

    private let sessionURL: URL
    private let connection: Int32
    private let register: Register
    private let copyImages: CopyImages
    private let dockOverride: DockOverride
    private let cursorIDs: [String: Int32]
    private let arrowIDs: [String: Int32]
    private let ibeamIDs: [String: Int32]
    private var arrows: [String] { arrowIDs.keys.sorted() }
    private var ibeams: [String] { ibeamIDs.keys.sorted() }

    public convenience init() throws {
        try self.init(sessionURL: CursorSession.defaultURL)
    }

    public init(sessionURL: URL) throws {
        self.sessionURL = sessionURL
        _ = NSApplication.shared
        guard let library = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_LAZY) else {
            throw WindowServerError("无法加载 SkyLight")
        }
        func load<T>(_ symbol: String, as type: T.Type) throws -> T {
            guard let address = dlsym(library, symbol) else {
                throw WindowServerError("当前 macOS 缺少 \(symbol)")
            }
            return unsafeBitCast(address, to: type)
        }

        let main = try load("CGSMainConnectionID", as: MainConnection.self)
        connection = main()
        guard connection > 0 else {
            throw WindowServerError("无法连接 WindowServer（连接 ID \(connection)），需要当前用户的 macOS 图形会话")
        }

        let nameForCursor = try load("CGSCursorNameForSystemCursor", as: CursorName.self)
        register = try load("CGSRegisterCursorWithImages", as: Register.self)
        copyImages = try load("CGSCopyRegisteredCursorImages", as: CopyImages.self)
        dockOverride = try load("CGSSetDockCursorOverride", as: DockOverride.self)
        var discovered: [String: Int32] = [:]
        for cursor in 0..<128 {
            guard let name = nameForCursor(Int32(cursor)) else { continue }
            let value = String(cString: name)
            if value.hasPrefix("com.apple.") { discovered[value] = Int32(cursor) }
        }
        cursorIDs = discovered
        var discoveredArrows = discovered.filter {
            $0.key.hasPrefix("com.apple.coregraphics.Arrow")
                && $0.key != CursorSystemMapping.arrowContextMenuIdentifier
        }
        if discoveredArrows["com.apple.coregraphics.Arrow"] == nil {
            discoveredArrows["com.apple.coregraphics.Arrow"] = 0
        }
        arrowIDs = discoveredArrows
        ibeamIDs = discovered.filter { $0.key.lowercased().contains("ibeam") }
    }

    private func names(for kind: CursorKind) -> [String] {
        CursorSystemMapping.names(for: kind, arrowAliases: arrows, ibeamAliases: ibeams)
    }

    private var supportedNames: [String] {
        CursorSystemMapping.allNames(arrowAliases: arrows, ibeamAliases: ibeams)
    }

    private lazy var missingCode: Int32? = {
        // The API does not document a portable "not registered" error. Ask
        // this login session about a name that has never been registered.
        if case let .unavailable(code) = try? lookup("org.pawcursor.probe." + UUID().uuidString) { return code }
        return nil
    }()

    private func lookup(_ name: String) throws -> Lookup {
        var size = CGSize.zero
        var hotSpot = CGPoint.zero
        var frames = 0
        var duration: CGFloat = 0
        var array: Unmanaged<CFArray>?
        let code = name.withCString {
            copyImages(connection, $0, &size, &hotSpot, &frames, &duration, &array)
        }
        guard code == 0 else { return .unavailable(code) }
        guard let array, let images = (array.takeRetainedValue() as NSArray) as? [CGImage],
              !images.isEmpty else {
            throw WindowServerError("\(name) 的 WindowServer 读回缺少图像")
        }
        return .image(CursorImage(size: size, hotSpot: hotSpot, frames: frames, duration: duration, images: images))
    }

    private func privateCursor(_ selectorName: String) -> NSCursor? {
        let selector = NSSelectorFromString(selectorName)
        guard NSCursor.responds(to: selector), let result = NSCursor.perform(selector) else { return nil }
        return result.takeUnretainedValue() as? NSCursor
    }

    private func stock(named name: String) throws -> CursorImage {
        if name == CursorSystemMapping.hiddenIdentifier {
            throw WindowServerError("隐藏光标 Empty 不参与备份和替换")
        }
        if let image = try? StockCursorAsset.image(named: name) {
            return image
        }
        if arrowIDs[name] != nil || name == CursorSystemMapping.browserArrowAlias
            || name == "com.apple.cursor.6" || name == "com.apple.coregraphics.Arrow"
            || name == "com.apple.coregraphics.ArrowS" {
            if name == "com.apple.coregraphics.ArrowCtx" { return try CursorImage(stock: .contextualMenu) }
            return try CursorImage(stock: .arrow)
        }
        if ibeamIDs[name] != nil || name == CursorSystemMapping.browserIBeamAlias
            || name == "com.apple.coregraphics.IBeam"
            || name == "com.apple.coregraphics.IBeamS"
            || name == "com.apple.coregraphics.IBeamXOR" {
            return try CursorImage(stock: .iBeam)
        }
        switch name {
        case "com.apple.cursor.13":
            return try CursorImage(stock: .pointingHand)
        case "com.apple.cursor.4", "com.apple.coregraphics.Wait":
            return try CursorImage(stock: privateCursor("busyButClickableCursor") ?? .operationNotAllowed)
        case "com.apple.cursor.12":
            return try CursorImage(stock: .openHand)
        case "com.apple.cursor.11":
            return try CursorImage(stock: .closedHand)
        case "com.apple.cursor.28":
            return try CursorImage(stock: privateCursor("_windowResizeEastWestCursor") ?? .resizeLeftRight)
        case "com.apple.cursor.32":
            return try CursorImage(stock: privateCursor("_windowResizeNorthSouthCursor") ?? .resizeUpDown)
        case "com.apple.cursor.34":
            return try CursorImage(stock: privateCursor("_windowResizeNorthWestSouthEastCursor") ?? .resizeLeftRight)
        case "com.apple.cursor.30":
            return try CursorImage(stock: privateCursor("_windowResizeNorthEastSouthWestCursor") ?? .resizeLeftRight)
        case "com.apple.cursor.3":
            return try CursorImage(stock: .operationNotAllowed)
        case "com.apple.cursor.20":
            return try CursorImage(stock: .crosshair)
        default:
            throw WindowServerError("没有 \(name) 的系统原图")
        }
    }

    private func stockReadBackCandidates(named name: String) throws -> [CursorImage] {
        if let id = arrowIDs[name], ProcessInfo.processInfo.operatingSystemVersion.majorVersion == 27 {
            let alternate = name == "com.apple.coregraphics.Arrow" ? arrowIDs["com.apple.coregraphics.ArrowS"] : nil
            return try StockCursorAsset.arrowReadBackCandidates(id: id, arrowS: alternate)
        }
        return try [stock(named: name)]
    }

    private func matchesStock(_ actual: CursorImage.Signature, named name: String) throws -> Bool {
        try stockReadBackCandidates(named: name).contains { candidate in
            try candidate.signature().matches(actual)
        }
    }

    private func themeImages(_ theme: CursorTheme, includeFallbacks: Bool = true) -> [String: CursorImage] {
        var images: [String: CursorImage] = [:]
        var appearances: [CursorKind: CursorImage] = [:]
        for kind in CursorKind.allCases {
            let artwork: CursorArtwork?
            if includeFallbacks {
                artwork = theme.artwork(for: kind)
            } else {
                artwork = theme.cursors.first(where: { $0.kind == kind })
            }
            guard let artwork else { continue }
            let appearance: CursorImage
            if let cached = appearances[artwork.kind] {
                appearance = cached
            } else {
                appearance = CursorImage(
                    size: CursorTheme.pointSize, hotSpot: artwork.hotSpot, frames: artwork.frameCount,
                    duration: artwork.frameDuration, images: artwork.representations
                )
                appearances[artwork.kind] = appearance
            }
            for name in names(for: kind) { images[name] = appearance }
        }
        return images
    }

    private var placeholderImages: [String: CursorImage] {
        let url = URL(fileURLWithPath: "art/placeholder", isDirectory: true)
        guard let placeholder = try? CursorTheme(directory: url) else { return [:] }
        return themeImages(placeholder, includeFallbacks: false)
    }

    private func orderedNames(for images: [String: CursorImage]) -> [String] {
        var seen = Set<String>()
        var result: [String] = []
        for kind in CursorKind.allCases {
            for name in names(for: kind)
            where images[name] != nil && seen.insert(name).inserted {
                result.append(name)
            }
        }
        return result
    }

    private func backupEntry(
        for name: String, previous: CursorSession?, placeholder: [String: CursorImage]
    ) throws -> CursorSession.Entry {
        switch try lookup(name) {
        case .image(let current):
            let currentSignature = try current.signature()
            if let old = previous?.entries[name], old.theme?.matches(currentSignature) == true {
                return CursorSession.Entry(
                    before: old.before, wasSystemDefault: old.wasSystemDefault, theme: old.theme
                )
            } else if try placeholder[name]?.signature().matches(currentSignature) == true {
                // The original spike could leave the known placeholder set
                // without a saved original. Capture the system cursor now.
                let original = try stock(named: name)
                guard try !original.signature().matches(currentSignature) else {
                    throw WindowServerError("无法区分 \(name) 的系统图和遗留占位图，未建立备份")
                }
                return try CursorSession.Entry(
                    before: CursorImage.Backup(original), wasSystemDefault: true, theme: nil
                )
            } else {
                let matchesSystem = (try? matchesStock(currentSignature, named: name)) == true
                return try CursorSession.Entry(
                    before: CursorImage.Backup(current), wasSystemDefault: matchesSystem, theme: nil
                )
            }
        case .unavailable(let code) where code == missingCode:
            return try CursorSession.Entry(
                before: CursorImage.Backup(stock(named: name)), wasSystemDefault: true, theme: nil
            )
        case .unavailable(let code):
            throw WindowServerError("无法在换上前备份 \(name)（\(code)）")
        }
    }

    private func prepareBackup(
        targetNames: Set<String>, orderedNames: [String]
    ) throws -> (backup: CursorSession, activeNames: [String]) {
        let previous = try CursorSession.load(from: sessionURL)
        let placeholder = placeholderImages
        var entries: [String: CursorSession.Entry] = [:]
        if let previous {
            for (name, entry) in previous.entries where !targetNames.contains(name) {
                entries[name] = entry
            }
        }
        for name in orderedNames where targetNames.contains(name) {
            do {
                entries[name] = try backupEntry(
                    for: name, previous: previous, placeholder: placeholder
                )
            } catch {
                // If one slot has no readable original on this OS version,
                // skip that single slot instead of failing the whole apply.
                if let old = previous?.entries[name] {
                    entries[name] = old
                }
            }
        }
        let backup = CursorSession(entries: entries)
        try backup.save(to: sessionURL)
        let activeNames = orderedNames.filter { entries[$0] != nil }
        return (backup, activeNames)
    }

    private func install(_ image: CursorImage, named name: String) throws {
        var seed: Int32 = 0
        let code = name.withCString {
            register(connection, $0, true, true, image.size, image.hotSpot, image.frames,
                     image.duration, image.images as CFArray, &seed)
        }
        guard code == 0 else { throw WindowServerError("注册失败（\(code)）") }
    }

    private func verify(
        _ signature: CursorImage.Signature, against observed: Lookup, restoring name: String? = nil
    ) throws {
        switch observed {
        case .image(let image):
            let actual = try image.signature()
            if signature.matches(actual) { return }
            // Only restore may accept another proven system variant. The
            // theme itself and backups of other cursors still match strictly.
            if let name, (try? matchesStock(signature, named: name)) == true,
               (try? matchesStock(actual, named: name)) == true {
                return
            }
            throw WindowServerError("读回与预期的图像、热点或帧数不一致")
        case .unavailable(let code):
            throw WindowServerError("WindowServer 读回失败（\(code)）")
        }
    }

    public func apply(_ theme: CursorTheme) throws {
        let requested = Set(theme.cursors.map(\.kind))
        guard requested.contains(.arrow), requested.contains(.link) else {
            throw WindowServerError("主题必须同时包含 arrow 和 link")
        }

        let images = themeImages(theme)
        let targetNames = orderedNames(for: images)
        let (backup, activeNames) = try prepareBackup(
            targetNames: Set(targetNames), orderedNames: targetNames
        )
        guard !activeNames.isEmpty else {
            throw WindowServerError("没有可换上的系统光标槽位")
        }
        let registrations = try activeNames.reduce(
            into: [String: (image: CursorImage, signature: CursorImage.Signature)]()
        ) { result, name in
            guard let image = images[name] else {
                throw WindowServerError("主题缺少 \(name)")
            }
            result[name] = try (image: image, signature: image.signature())
        }

        // Arrow can read back through ArrowS. Finish writing every alias
        // before comparing any of them to the theme, and commit the new
        // theme signature only after every install and verify succeeds.
        do {
            try CursorApply.run(
                names: activeNames,
                install: { name in
                    guard let entry = registrations[name] else {
                        throw WindowServerError("光标素材缺少 \(name)")
                    }
                    do {
                        try install(entry.image, named: name)
                    } catch {
                        throw WindowServerError("\(name)：\(error.localizedDescription)")
                    }
                },
                refresh: {
                    dockOverride(connection, false)
                },
                verify: { name in
                    guard let entry = registrations[name] else {
                        throw WindowServerError("光标素材缺少 \(name)")
                    }
                    do {
                        try verify(entry.signature, against: lookup(name))
                    } catch {
                        throw WindowServerError("\(name)：\(error.localizedDescription)")
                    }
                },
                commit: {
                    var committed = backup.entries
                    for (name, registration) in registrations {
                        guard let entry = backup.entries[name] else {
                            throw WindowServerError("没有 \(name) 的换上前备份")
                        }
                        committed[name] = entry.committing(theme: registration.signature)
                    }
                    try CursorSession(entries: committed).save(to: sessionURL)
                },
                rollback: { names in
                    restore(backup, names: names)
                }
            )
        } catch let failure as CursorApply.Failure {
            let detail = failure.rollback.map(restoreLine).joined(separator: "\n")
            throw WindowServerError("换上失败：\(failure.cause.localizedDescription)\n\(detail)")
        }
    }

    private enum RestorationTarget {
        case write(CursorImage)
        case keepRegistered(CursorImage.Signature)
        case keepUnregistered(Int32)
    }

    private func restore(_ backup: CursorSession, names: [String]) -> [CursorRestoration.Result] {
        let targets = names.reduce(into: [String: Result<RestorationTarget, Error>]()) { result, name in
            result[name] = Result {
                guard let entry = backup.entries[name] else {
                    throw WindowServerError("没有该光标的换上前备份")
                }
                return try .write(entry.before.appearance())
            }
        }
        return restore(targets, names: names)
    }

    private func recoverLegacyPlaceholder() -> [CursorRestoration.Result] {
        let placeholder = placeholderImages
        let targets = supportedNames.reduce(into: [String: Result<RestorationTarget, Error>]()) { result, name in
            result[name] = Result {
                switch try lookup(name) {
                case .unavailable(let code) where code == missingCode:
                    return .keepUnregistered(code)
                case .unavailable(let code):
                    throw WindowServerError("不能确认现有光标（\(code)）")
                case .image(let image):
                    let current = try image.signature()
                    let original = try stock(named: name)
                    let systemSignature = try original.signature()
                    if try placeholder[name]?.signature().matches(current) == true {
                        guard !systemSignature.matches(current) else {
                            throw WindowServerError("系统图和遗留占位图无法区分")
                        }
                        return .write(original)
                    }
                    if try matchesStock(current, named: name) { return .keepRegistered(current) }
                    throw WindowServerError("没有备份，当前光标也不是已知的旧版占位图")
                }
            }
        }
        return restore(targets, names: supportedNames)
    }

    private func restore(
        _ targets: [String: Result<RestorationTarget, Error>], names: [String]
    ) -> [CursorRestoration.Result] {
        func target(_ name: String) throws -> RestorationTarget {
            guard let value = targets[name] else { throw WindowServerError("没有该光标的还原目标") }
            return try value.get()
        }

        var needsRefresh = false
        return CursorRestoration.run(names: names, write: { name in
            if case let .write(image) = try target(name) {
                needsRefresh = true
                try install(image, named: name)
            }
        }, readBack: { name in
            if needsRefresh {
                dockOverride(connection, false)
                needsRefresh = false
            }
            let observed = try lookup(name)
            switch try target(name) {
            case .write(let image):
                try verify(image.signature(), against: observed, restoring: name)
            case .keepRegistered(let expected):
                try verify(expected, against: observed, restoring: name)
            case .keepUnregistered(let expected):
                guard case let .unavailable(code) = observed, code == expected else {
                    throw WindowServerError("读回时发现了新的光标覆盖")
                }
            }
        })
    }

    private func restoreLine(_ result: CursorRestoration.Result) -> String {
        let state = result.verified ? "已恢复（读回复核通过）" : "未确认恢复（\(result.readBackError ?? "读回失败")）"
        let detail = result.writeError.map { "；写回错误：\($0)" } ?? ""
        return "\(result.name)：\(state)\(detail)"
    }

    public func restore() throws {
        let results: [CursorRestoration.Result]
        if let backup = try CursorSession.load(from: sessionURL) {
            results = restore(backup, names: backup.entries.keys.sorted())
        } else {
            results = recoverLegacyPlaceholder()
        }
        let report = results.map(restoreLine).joined(separator: "\n")
        guard results.allSatisfy({ $0.verified && $0.writeError == nil }) else {
            throw WindowServerError("还原有错误：\n\(report)")
        }
        print(report)
    }

    private func kindLabel(for name: String) -> String {
        guard let kind = CursorSystemMapping.kind(
            for: name, arrowAliases: arrows, ibeamAliases: ibeams
        ) else { return "光标" }
        switch kind {
        case .arrow: return "箭头"
        case .link: return "链接手"
        default: return kind.rawValue
        }
    }

    public func printStatus(detail: Bool) {
        let backup: CursorSession?
        do {
            backup = try CursorSession.load(from: sessionURL)
        } catch {
            backup = nil
            print("无法读取本程序的记录：\(error.localizedDescription)")
        }

        let placeholder = placeholderImages
        for name in supportedNames {
            let kind = kindLabel(for: name)
            do {
                let label: String
                let observed = try lookup(name)
                switch observed {
                case .unavailable(let code):
                    label = code == missingCode ? "系统默认（没有注册覆盖）" : "状态未知（读回返回 \(code)）"
                case .image(let current):
                    let actual = try current.signature()
                    let entry = backup?.entries[name]
                    if try entry?.theme?.matches(actual) == true || placeholder[name]?.signature().matches(actual) == true {
                        label = "本程序的图"
                    } else if let entry, (try? entry.before.appearance().signature().matches(actual)) == true {
                        label = entry.wasSystemDefault ? "系统默认（匹配保存的原图）" : "匹配换上前的光标"
                    } else if (try? matchesStock(actual, named: name)) == true {
                        label = "系统默认（匹配系统原图）"
                    } else {
                        label = "其他光标或无法识别的系统变体"
                    }
                }
                print("\(kind) \(name)：\(label)")
                if detail, case let .image(current) = observed {
                    do {
                        let actual = try current.signature()
                        let variants = try stockReadBackCandidates(named: name)
                        let match = try variants.first { try $0.signature().matches(actual) }
                        let reference = try match ?? stock(named: name)
                        try current.diagnosticLines(comparedTo: reference).forEach { print($0) }
                    } catch {
                        print("  无法对照原图：\(error.localizedDescription)")
                    }
                }
            } catch {
                print("\(kind) \(name)：状态未知（\(error.localizedDescription)）")
            }
        }
    }

    public func smokeTest(_ theme: CursorTheme) throws {
        try apply(theme)
        try restore()
    }
}

public struct WindowServerError: LocalizedError {
    public let errorDescription: String?
    public init(_ message: String) { errorDescription = message }
}
