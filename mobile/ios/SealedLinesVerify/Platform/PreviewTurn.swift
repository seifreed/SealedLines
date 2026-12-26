@preconcurrency import AVFoundation
import Foundation

/// La conexión de vídeo de la vista previa, por lo que aquí se le pide: girar
/// la imagen. La de verdad es `AVCaptureConnection`, que ya lo tiene todo.
@MainActor
protocol PreviewConnection: AnyObject {
    func isVideoRotationAngleSupported(_ videoRotationAngle: CGFloat) -> Bool

    var videoRotationAngle: CGFloat { get set }
}

/// El giro de la vista previa: la imagen se ve derecha con el dispositivo en
/// cualquier posición.
///
/// La conexión que hay que girar no existe hasta que la sesión de captura
/// tiene su entrada, y eso ocurre en otra cola, después de montar la vista.
/// Con el dispositivo quieto no cambia el ángulo ni se recoloca la vista, así
/// que nada volvería a intentarlo y una lectura abierta en apaisado se quedaría
/// girada. Por eso el giro se aplica también cuando la sesión avisa de que ha
/// arrancado, que es cuando la conexión ya está.
@MainActor
final class PreviewTurn {
    private let angle: @MainActor () -> CGFloat?
    private let connection: @MainActor () -> PreviewConnection?
    private var started: Subscription?

    /// - Parameters:
    ///   - session: sesión de captura cuya vista previa se gira
    ///   - angle: ángulo con el que la imagen se ve derecha ahora
    ///   - connection: conexión de la vista previa; `nil` mientras no exista
    init(
        session: AVCaptureSession, center: NotificationCenter = .default,
        angle: @escaping @MainActor () -> CGFloat?, connection: @escaping @MainActor () -> PreviewConnection?
    ) {
        self.angle = angle
        self.connection = connection
        started = Subscription(center: center, name: AVCaptureSession.didStartRunningNotification, object: session) {
            [weak self] in self?.apply()
        }
        apply()
    }

    /// Gira la imagen al ángulo de ahora, si ya hay conexión y lo admite.
    func apply() {
        if let angle = angle(), let connection = connection(), connection.isVideoRotationAngleSupported(angle) {
            connection.videoRotationAngle = angle
        }
    }
}
