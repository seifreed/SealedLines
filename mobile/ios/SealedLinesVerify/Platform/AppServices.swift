import Foundation

/// Hilos y sesión del núcleo, con la vida del proceso. La cola del núcleo
/// atiende en orden todas las llamadas al verificador y las imágenes de la
/// cámara.
@MainActor
final class AppServices {
    static let shared = AppServices()

    /// Única cola que habla con el núcleo.
    let coreQueue = DispatchQueue(label: "org.sealedlines.verify.nucleo")
    private let ioQueue = DispatchQueue(label: "org.sealedlines.verify.archivos", attributes: .concurrent)
    /// Peticiones a la sesión del núcleo, que es una sola en todo el proceso.
    private let requests = Requests()
    private let engine: Engine = CoreEngine()

    let main: Executor = { DispatchQueue.main.async(execute: $0) }

    /// Estado nuevo de la aplicación, con el núcleo vacío.
    func newPresenter() -> Presenter {
        let presenter = Presenter(
            engine: engine,
            requests: requests,
            io: { [ioQueue] in ioQueue.async(execute: $0) },
            core: { [coreQueue] in coreQueue.async(execute: $0) },
            main: main)
        presenter.home()
        return presenter
    }

    /// La pantalla de una escena, con la cámara y el permiso del dispositivo.
    func newShell() -> Shell {
        Shell(
            presenter: newPresenter(),
            access: SystemCameraAccess(),
            cameras: { [coreQueue] pixelLimit, listener in
                DeviceCamera(pixelLimit: pixelLimit, coreQueue: coreQueue, listener: listener)
            },
            main: main)
    }
}
