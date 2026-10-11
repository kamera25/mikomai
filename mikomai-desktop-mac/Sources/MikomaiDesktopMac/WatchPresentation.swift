import Foundation
import MikomaiBindings

typealias NativeWatch = WatchDefinition
struct WatchAlert: Identifiable {
    let id = UUID()
    let message: String
}
final class WatchEventListener: EventListener, @unchecked Sendable {
    let onRun: @Sendable (WatchRunResult) -> Void
    init(onRun: @escaping @Sendable (WatchRunResult) -> Void) { self.onRun = onRun }
    func onEvent(event: TaskEvent) {
        if case let .watchRun(result) = event.payload { onRun(result) }
    }
}
