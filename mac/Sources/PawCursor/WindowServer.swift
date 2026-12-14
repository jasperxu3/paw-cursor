import AppKit
import Darwin
import PawCursorCore

// Registration ABI and arrow alias approach reference kgoh's MIT-licensed capeapply:
// https://github.com/tonsky/macos-cursors-comic-book/blob/main/launchagent/capeapply.m
// Readback ABI reference: https://github.com/NUIKit/CGSInternal/blob/master/CGSCursor.h
@MainActor
final class WindowServer {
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

    private let connection: Int32
    private let register: Register
    private let copyImages: CopyImages
    private let dockOverride: DockOverride
    private let arrowIDs: [String: Int32]
    private var arrows: [String] { arrowIDs.keys.sorted() }

    init() throws {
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
        var discovered: [String: Int32] = ["com.apple.coregraphics.Arrow": 0]
        for cursor in 0..<128 {
            guard let name = nameForCursor(Int32(cursor)) else { continue }
            let value = String(cString: name)
            if value.hasPrefix("com.apple.coregraphics.Arrow") { discovered[value] = Int32(cursor) }
        }
        arrowIDs = discovered
    }

    private func names(for kind: CursorKind) -> [String] {
        switch kind {
        case .arrow: arrows
        case .link: ["com.apple.cursor.13"]
        default: []
        }
    }

    private var supportedNames: [String] { arrows + names(for: .link) }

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

    private func stock(named name: String) throws -> CursorImage {
        if let id = arrowIDs[name], ProcessInfo.processInfo.operatingSystemVersion.majorVersion == 27 {
            return try StockCursorAsset.arrow(id: id)
        }
        if name == "com.apple.cursor.13" { return try CursorImage(stock: .pointingHand) }
        if name == "com.apple.coregraphics.ArrowCtx" { return try CursorImage(stock: .contextualMenu) }
        return try CursorImage(stock: .arrow)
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

    private func themeImages(_ theme: CursorTheme) -> [String: CursorImage] {
        var images: [String: CursorImage] = [:]
        for artwork in theme.cursors {
            let appearance = CursorImage(
                size: CursorTheme.pointSize, hotSpot: artwork.hotSpot, frames: artwork.frameCount,
                duration: artwork.frameDuration, images: artwork.representations
            )
            for name in names(for: artwork.kind) { images[name] = appearance }
        }
        return images
    }

    private var placeholderImages: [String: CursorImage] {
        let url = URL(fileURLWithPath: "art/placeholder", isDirectory: true)
        guard let placeholder = try? CursorTheme(directory: url) else { return [:] }
        return themeImages(placeholder)
    }

    private func prepareBackup() throws -> CursorSession {
        let previous = try CursorSession.load()
        let placeholder = placeholderImages
        var entries: [String: CursorSession.Entry] = [:]
        for name in supportedNames {
            switch try lookup(name) {
            case .image(let current):
                let currentSignature = try current.signature()
                if let old = previous?.entries[name], old.theme?.matches(currentSignature) == true {
                    entries[name] = CursorSession.Entry(
                        before: old.before, wasSystemDefault: old.wasSystemDefault, theme: old.theme
                    )
                } else if try placeholder[name]?.signature().matches(currentSignature) == true {
                    // The original spike could leave the known placeholder set
                    // without a saved original. Capture the system cursor now.
                    let original = try stock(named: name)
                    guard try !original.signature().matches(currentSignature) else {
                        throw WindowServerError("无法区分 \(name) 的系统图和遗留占位图，未建立备份")
                    }
                    entries[name] = try CursorSession.Entry(
                        before: CursorImage.Backup(original), wasSystemDefault: true, theme: nil
                    )
                } else {
                    let matchesSystem = (try? matchesStock(currentSignature, named: name)) == true
                    entries[name] = try CursorSession.Entry(
                        before: CursorImage.Backup(current), wasSystemDefault: matchesSystem, theme: nil
                    )
                }
            case .unavailable(let code) where code == missingCode:
                entries[name] = try CursorSession.Entry(
                    before: CursorImage.Backup(stock(named: name)), wasSystemDefault: true, theme: nil
                )
            case .unavailable(let code):
                throw WindowServerError("无法在换上前备份 \(name)（\(code)）")
            }
        }
        let backup = CursorSession(entries: entries)
        try backup.save()
        return backup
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

    func apply(_ theme: CursorTheme) throws {
        let requested = Set(theme.cursors.map(\.kind))
        guard requested == Set([.arrow, .link]) else {
            throw WindowServerError("打样工具只应用 arrow 和 link，主题必须同时包含这两项")
        }

        let images = themeImages(theme)
        let registrations = try supportedNames.reduce(
            into: [String: (image: CursorImage, signature: CursorImage.Signature)]()
        ) { result, name in
            guard let image = images[name] else {
                throw WindowServerError("主题缺少 \(name)")
            }
            result[name] = try (image: image, signature: image.signature())
        }
        let backup = try prepareBackup()

        // Arrow can read back through ArrowS. Finish writing every alias
        // before comparing any of them to the theme, and commit the new
        // theme signature only after every install and verify succeeds.
        do {
            try CursorApply.run(
                names: supportedNames,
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
                    let committed = try backup.entries.reduce(into: [String: CursorSession.Entry]()) { result, pair in
                        guard let entry = registrations[pair.key] else {
                            throw WindowServerError("光标素材缺少 \(pair.key)")
                        }
                        result[pair.key] = pair.value.committing(theme: entry.signature)
                    }
                    try CursorSession(entries: committed).save()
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

    func restore() throws {
        let results: [CursorRestoration.Result]
        if let backup = try CursorSession.load() {
            results = restore(backup, names: supportedNames)
        } else {
            results = recoverLegacyPlaceholder()
        }
        let report = results.map(restoreLine).joined(separator: "\n")
        guard results.allSatisfy({ $0.verified && $0.writeError == nil }) else {
            throw WindowServerError("还原有错误：\n\(report)")
        }
        print(report)
    }

    func printStatus(detail: Bool) {
        let backup: CursorSession?
        do {
            backup = try CursorSession.load()
        } catch {
            backup = nil
            print("无法读取本程序的记录：\(error.localizedDescription)")
        }

        let placeholder = placeholderImages
        for name in supportedNames {
            let kind = arrows.contains(name) ? "箭头" : "链接手"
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

    func smokeTest(_ theme: CursorTheme) throws {
        try apply(theme)
        try restore()
    }
}

struct WindowServerError: LocalizedError {
    let errorDescription: String?
    init(_ message: String) { errorDescription = message }
}
