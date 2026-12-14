import Foundation

public struct CursorApply {
    public struct Failure: Error, LocalizedError, Sendable {
        public let cause: Error
        public let rollback: [CursorRestoration.Result]

        public var errorDescription: String? { cause.localizedDescription }
    }

    public static func run(
        names: [String],
        install: (String) throws -> Void,
        refresh: () -> Void = {},
        verify: (String) throws -> Void,
        commit: () throws -> Void,
        rollback: ([String]) -> [CursorRestoration.Result]
    ) throws {
        do {
            for name in names {
                try install(name)
            }
            refresh()
            for name in names {
                try verify(name)
            }
            try commit()
        } catch {
            throw Failure(cause: error, rollback: rollback(names))
        }
    }
}
