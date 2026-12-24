import Foundation

/// Un aviso del sistema que se atiende en el hilo principal y que se da de baja
/// al soltar esta referencia.
final class Subscription {
    private let center: NotificationCenter
    private let token: NSObjectProtocol

    /// - Parameters:
    ///   - object: quien lo envía; los de otros no se atienden
    ///   - accepts: qué avisos se atienden, por lo que traen; por omisión, todos
    init(
        center: NotificationCenter, name: Notification.Name, object: AnyObject,
        where accepts: @escaping @Sendable (Notification) -> Bool = { _ in true },
        _ received: @escaping @MainActor () -> Void
    ) {
        self.center = center
        token = center.addObserver(forName: name, object: object, queue: .main) { notice in
            if accepts(notice) {
                MainActor.assumeIsolated(received)
            }
        }
    }

    deinit {
        center.removeObserver(token)
    }
}
