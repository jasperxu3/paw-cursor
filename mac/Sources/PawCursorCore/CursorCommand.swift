import Foundation

public enum CursorCommand: Equatable, Sendable {
    case validate(String)
    case apply(String, scale: Double)
    case smokeTest(String, scale: Double)
    case status(detail: Bool)
    case restore
}

public struct CursorCommandError: LocalizedError, Equatable, Sendable {
    public let errorDescription: String?

    public init(_ message: String) {
        errorDescription = message
    }
}

public enum CursorCommandParser {
    public static func parse(_ arguments: [String]) throws -> CursorCommand {
        guard let command = arguments.first else {
            throw CursorCommandError("缺少命令")
        }
        let rest = Array(arguments.dropFirst())
        switch command {
        case "validate":
            guard rest.count == 1, !rest[0].hasPrefix("--") else {
                throw CursorCommandError("用法：paw-cursor validate <主题目录>")
            }
            return .validate(rest[0])
        case "apply":
            return try parseThemeCommand(rest) { .apply($0, scale: $1) }
        case "smoke-test":
            return try parseThemeCommand(rest) { .smokeTest($0, scale: $1) }
        case "status":
            if rest.isEmpty { return .status(detail: false) }
            if rest == ["--detail"] { return .status(detail: true) }
            throw CursorCommandError("用法：paw-cursor status [--detail]")
        case "restore":
            guard rest.isEmpty else {
                throw CursorCommandError("用法：paw-cursor restore")
            }
            return .restore
        default:
            throw CursorCommandError("未知命令：\(command)")
        }
    }

    private static func parseThemeCommand(
        _ arguments: [String],
        make: (String, Double) -> CursorCommand
    ) throws -> CursorCommand {
        var directory: String?
        var scale = CursorScale.defaultScale
        var sawScale = false
        var index = 0
        while index < arguments.count {
            let argument = arguments[index]
            if argument == "--scale" {
                guard !sawScale else {
                    throw CursorCommandError("--scale 只能指定一次")
                }
                guard index + 1 < arguments.count else {
                    throw CursorCommandError("--scale 缺少倍率数值（0.5～1.0）")
                }
                let raw = arguments[index + 1]
                guard let value = Double(raw), CursorScale.isValid(value) else {
                    throw CursorCommandError("--scale 必须是 0.5～1.0 之间的数字：\(raw)")
                }
                scale = value
                sawScale = true
                index += 2
            } else if argument.hasPrefix("--") {
                throw CursorCommandError("未知参数：\(argument)")
            } else {
                guard directory == nil else {
                    throw CursorCommandError("只能指定一个主题目录")
                }
                directory = argument
                index += 1
            }
        }
        guard let directory else {
            throw CursorCommandError("缺少主题目录")
        }
        return make(directory, scale)
    }
}
