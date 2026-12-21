import Foundation

/// Observe on the posting thread without blocking it on the main queue.
/// Only a signal crosses queues. Dropping the token also suppresses queued
/// work, even when the original observer has already received the notification.
final class MainObservation {
    @MainActor
    private final class Delivery {
        let action: @MainActor () -> Void
        init(_ action: @escaping @MainActor () -> Void) { self.action = action }
    }

    private let center: NotificationCenter
    private let token: NSObjectProtocol
    private let delivery: Delivery

    @MainActor
    init(_ name: Notification.Name, center: NotificationCenter = .default, object: AnyObject? = nil,
         matching: @escaping @Sendable (Notification) -> Bool = { _ in true },
         action: @escaping @MainActor () -> Void) {
        let delivery = Delivery(action)
        self.delivery = delivery
        self.center = center
        token = center.addObserver(forName: name, object: object, queue: nil) { @Sendable [weak delivery] note in
            guard matching(note) else { return }
            DispatchQueue.main.async { [weak delivery] in delivery?.action() }
        }
    }

    deinit { center.removeObserver(token) }
}
