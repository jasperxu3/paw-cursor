import Darwin
import Foundation
import PawCursorCore
import PawCursorKit

@main
struct CLI {
    @MainActor
    static func main() {
        do {
            let arguments = Array(CommandLine.arguments.dropFirst())
            switch arguments.first {
            case "--help", "-h", nil:
                print(usage)
            case "validate" where arguments.count == 2:
                let theme = try loadTheme(arguments[1])
                let states = theme.cursors.map { "\($0.kind.rawValue)（\($0.frameCount) 帧）" }
                print("已验证 \(theme.name)：\(states.joined(separator: "、"))")
            case "apply" where arguments.count == 2:
                let theme = try loadTheme(arguments[1])
                try WindowServer().apply(theme)
                print("已换上 \(theme.name)，\(theme.cursors.count) 种光标均已从 WindowServer 读回")
            case "status" where arguments.count == 1 || arguments == ["status", "--detail"]:
                try WindowServer().printStatus(detail: arguments.count == 2)
            case "restore" where arguments.count == 1:
                try WindowServer().restore()
                print("已还原并复核系统鼠标")
            case "smoke-test" where arguments.count == 2:
                let theme = try loadTheme(arguments[1])
                try WindowServer().smokeTest(theme)
                print("已完成换上读回、写回原图和还原复核")
            default:
                writeError(usage)
                exit(2)
            }
        } catch {
            writeError(error.localizedDescription)
            exit(1)
        }
    }

    private static func loadTheme(_ path: String) throws -> CursorTheme {
        try CursorTheme(directory: URL(fileURLWithPath: path, isDirectory: true))
    }

    private static func writeError(_ message: String) {
        FileHandle.standardError.write(Data((message + "\n").utf8))
    }

    private static let usage = """
    用法：paw-cursor validate <主题目录>
          paw-cursor apply <主题目录>
          paw-cursor status [--detail]
          paw-cursor restore
          paw-cursor smoke-test <主题目录>
    """
}
