import Foundation
import UIKit

/// Raíz de composición: lo único que conoce a la vez las piezas de la
/// presentación y los adaptadores del dispositivo, y los une. Lleva también
/// los hilos y la sesión del núcleo, con la vida del proceso. La cola del
/// núcleo atiende en orden todas las llamadas al verificador y las imágenes de
/// la cámara.
@MainActor
final class AppServices {
    static let shared = AppServices()

    /// Única cola que habla con el núcleo.
    let coreQueue = DispatchQueue(label: "org.sealedlines.verify.nucleo")
    private let ioQueue = DispatchQueue(label: "org.sealedlines.verify.archivos", attributes: .concurrent)
    /// Peticiones a la sesión del núcleo, que es una sola en todo el proceso.
    private let requests = Requests()
    private let engine: Engine = CoreEngine()

    let main: MainExecutor = { task in DispatchQueue.main.async { task() } }

    /// Estado nuevo de la aplicación, con el núcleo vacío.
    func newPresenter() -> Presenter {
        let presenter = Presenter(
            engine: engine,
            requests: requests,
            io: { [ioQueue] in ioQueue.async(execute: $0) },
            core: { [coreQueue] in coreQueue.async(execute: $0) },
            main: main,
            diagnostics: SystemDiagnostics())
        presenter.home()
        return presenter
    }

    /// La pantalla de una escena, con la cámara, el permiso, los documentos y
    /// los textos del dispositivo.
    func newShell() -> Shell {
        Shell(
            presenter: newPresenter(),
            access: SystemCameraAccess(),
            cameras: { [coreQueue] pixelLimit, listener in
                DeviceCamera(pixelLimit: pixelLimit, coreQueue: coreQueue, listener: listener)
            },
            documents: DeviceDocuments(copies: .ofTheApplication()),
            catalogs: BundleCatalogs(),
            memory: StoredLanguage(),
            clipboard: LocalClipboard(),
            main: main)
    }

    /// La imagen de una cámara en pantalla. Solo la del dispositivo tiene una.
    let previews: CameraPreviews = { camera in
        (camera as? DeviceCamera)?.makePreview()
    }
}
