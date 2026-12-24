/// Permiso de cámara tal como lo da el sistema.
enum CameraPermission: Sendable {
    case granted
    case denied
    /// La persona todavía no ha contestado nunca.
    case undetermined
}

/// Acceso al permiso de cámara del sistema.
@MainActor
protocol CameraAccess {
    func status() -> CameraPermission

    /// Pregunta a la persona. La respuesta llega en el hilo principal.
    func request(_ answer: @escaping @MainActor (Bool) -> Void)
}

/// «Leer códigos con la cámara»: empieza la lectura si hay permiso, lo pide si
/// nunca se ha contestado y avisa si está denegado.
///
/// Una petición de permiso interrumpida no es un permiso denegado. Si mientras
/// la pregunta está delante llega otra petición (un «Abrir con», por ejemplo),
/// la respuesta ya no la espera nadie: ni empieza una lectura sobre el archivo
/// que se comprueba ni vuelve al inicio con un aviso, que dejaría sin vigencia
/// esa comprobación. Y mientras hay una pregunta delante no se hace otra.
@MainActor
final class ScanRequest {
    private let access: CameraAccess
    private let presenter: Presenter
    private var asking = false

    init(access: CameraAccess, presenter: Presenter) {
        self.access = access
        self.presenter = presenter
    }

    func start() {
        switch access.status() {
        case .granted:
            presenter.scan()
        case .denied:
            presenter.cameraDenied()
        case .undetermined:
            ask()
        }
    }

    private func ask() {
        guard !asking else {
            return
        }
        asking = true
        let ticket = presenter.state.ticket
        access.request { [self] granted in
            asking = false
            guard presenter.state.ticket == ticket else {
                return
            }
            if granted {
                presenter.scan()
            } else {
                presenter.cameraDenied()
            }
        }
    }
}
