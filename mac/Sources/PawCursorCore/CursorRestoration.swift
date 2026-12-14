import Foundation

public struct CursorRestoration {
    public struct Result: Sendable {
        public let name: String
        public let writeError: String?
        public let readBackError: String?

        public init(name: String, writeError: String?, readBackError: String?) {
            self.name = name
            self.writeError = writeError
            self.readBackError = readBackError
        }

        public var verified: Bool { readBackError == nil }
    }

    public static func run(
        names: [String],
        write: (String) throws -> Void,
        readBack: (String) throws -> Void
    ) -> [Result] {
        var writes: [String: String] = [:]
        for name in names {
            do { try write(name) }
            catch { writes[name] = error.localizedDescription }
        }
        return names.map { name in
            let readBackError: String?
            do {
                try readBack(name)
                readBackError = nil
            } catch {
                readBackError = error.localizedDescription
            }
            return Result(name: name, writeError: writes[name], readBackError: readBackError)
        }
    }
}
