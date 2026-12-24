import Foundation
import UIKit

/// Lo que la pantalla recibe de una lectura con la cámara.
struct CameraListener: Sendable {
    /// Imagen de luminancia. En el hilo del núcleo.
    let frame: @Sendable (_ width: Int, _ height: Int, _ luma: Data) -> Void
    /// No hay cámara, no se pudo usar o dejó de estar disponible. En cualquier hilo.
    let unavailable: @Sendable () -> Void
}

/// La cámara de una lectura. Vive lo que la pantalla de lectura; `stop` la
/// suelta. Detrás de este protocolo está todo lo que necesita un dispositivo
/// con cámara: el resto de la aplicación se prueba sin ella.
@MainActor
protocol Camera: AnyObject {
    /// Vista con la imagen de la cámara; `nil` si no hay cámara que enseñar.
    func makePreview() -> UIView?

    /// Enciende la cámara. Las imágenes y los fallos llegan a su `CameraListener`.
    func start()

    /// Suelta la cámara. Se puede llamar más de una vez.
    func stop()
}

/// Crea la cámara de una lectura.
/// - Parameter pixelLimit: píxeles que el núcleo admite en una imagen
typealias CameraFactory = @MainActor (_ pixelLimit: Int, _ listener: CameraListener) -> Camera
