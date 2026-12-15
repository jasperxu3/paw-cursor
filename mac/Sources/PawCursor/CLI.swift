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
            if arguments.isEmpty || arguments == ["--help"] || arguments == ["-h"] {
                print(usage)
                return
            }
            switch try CursorCommandParser.parse(arguments) {
            case .validate(let directory):
                let theme = try loadTheme(directory)
                let states = theme.cursors.map { "\($0.kind.rawValue)（\($0.frameCount) 帧）" }
                print("已验证 \(theme.name)：\(states.joined(separator: "、"))")
            case .apply(let directory, let scale):
                let theme = try loadTheme(directory)
                try WindowServer().apply(theme, scale: scale)
                print("已换上 \(theme.name)（\(formatScale(scale))），\(theme.cursors.count) 种光标均已从 WindowServer 读回")
            case .status(let detail):
                try WindowServer().printStatus(detail: detail)
            case .restore:
                try WindowServer().restore()
                print("已还原并复核系统鼠标")
            case .smokeTest(let directory, let scale):
                let theme = try loadTheme(directory)
                try WindowServer().smokeTest(theme, scale: scale)
                print("已完成换上读回、写回原图和还原复核")
            }
        } catch {
            writeError(error.localizedDescription)
            exit(1)
        }
    }

    private static func loadTheme(_ path: String) throws -> CursorTheme {
        try CursorTheme(directory: URL(fileURLWithPath: path, isDirectory: true))
    }

    private static func formatScale(_ scale: Double) -> String {
        let percent = Int((CursorScale.clamped(scale) * 100).rounded())
        return "\(percent)%"
    }

    private static func writeError(_ message: String) {
        FileHandle.standardError.write(Data((message + "\n").utf8))
    }

    private static let usage = """
    用法：paw-cursor validate <主题目录>
          paw-cursor apply <主题目录> [--scale <0.5~1.0>]
          paw-cursor status [--detail]
          paw-cursor restore
          paw-cursor smoke-test <主题目录> [--scale <0.5~1.0>]
    """
}
