import Foundation
import Observation

/// Lo que une el estado con la pantalla: recibe cada `ViewState` del
/// `Presenter` y lo publica para que SwiftUI lo pinte, enciende la cámara solo
/// con la lectura delante (`CameraGate`) y lleva al `Presenter` lo que hace la
/// persona. No decide nada ni guarda estado propio, salvo la cámara y el idioma
/// elegido.
@MainActor
@Observable
final class Shell: PresenterView {
    /// Clave con la que se recuerda el idioma elegido. Es lo único que la
    /// aplicación guarda, y no es contenido: una etiqueta de idioma.
    static let languageKey = "language"

    private(set) var state: ViewState
    /// Cámara de la lectura en curso; `nil` si no se está leyendo.
    private(set) var camera: Camera?
    private(set) var catalog: Catalog
    /// Idioma elegido en la aplicación; `nil` para seguir el del sistema.
    private(set) var language: Language?
    /// Idiomas que se pueden elegir: los que la aplicación trae.
    let languages: [Language]

    @ObservationIgnored let presenter: Presenter
    @ObservationIgnored private let scanRequest: ScanRequest
    @ObservationIgnored private let cameras: CameraFactory
    @ObservationIgnored private let settings: UserDefaults
    @ObservationIgnored private let main: Executor
    @ObservationIgnored private let app: Bundle
    @ObservationIgnored private var gate = CameraGate()
    @ObservationIgnored private var foreground = false

    init(
        presenter: Presenter, access: CameraAccess, cameras: @escaping CameraFactory,
        main: @escaping Executor, settings: UserDefaults = .standard, app: Bundle = .main
    ) {
        self.presenter = presenter
        self.scanRequest = ScanRequest(access: access, presenter: presenter)
        self.cameras = cameras
        self.settings = settings
        self.main = main
        self.state = presenter.state
        let offered = Language.offered(among: Catalog.folders(in: app))
        let chosen = settings.string(forKey: Self.languageKey)
            .flatMap(Language.init(rawValue:))
            .flatMap { offered.contains($0) ? $0 : nil }
        self.languages = offered
        self.language = chosen
        self.catalog = Catalog.of(chosen, in: app)
        self.app = app
        presenter.attach(self)
    }

    func render(_ next: ViewState) {
        // La cámara se suelta antes de retirar su imagen de la pantalla.
        if gate.release(next, foreground: foreground) {
            camera?.stop()
            camera = nil
        }
        if state != next {
            state = next
        }
        if gate.acquire(next, foreground: foreground) {
            openCamera(next.ticket)
        }
    }

    /// La aplicación está delante y puede usar la cámara, o deja de estarlo.
    func foreground(_ active: Bool) {
        foreground = active
        if !active {
            presenter.leave()
        }
        render(presenter.state)
    }

    /// La pantalla se cierra y no vuelve.
    func close() {
        presenter.detach()
        presenter.close()
        render(presenter.state)
    }

    // MARK: - Lo que hace la persona

    /// Archivo elegido en el selector o entregado por otra aplicación.
    func open(_ url: URL) {
        presenter.open(FileSource(url: url))
    }

    func scan() {
        scanRequest.start()
    }

    func home() {
        presenter.home()
    }

    func typed(_ reference: String) {
        presenter.reference(reference)
    }

    func compare() {
        presenter.compare()
    }

    @discardableResult
    func back() -> Bool {
        presenter.back()
    }

    /// Cambia el idioma de la aplicación; `nil` vuelve al del sistema. Como el
    /// estado guarda códigos y no textos, un veredicto a la vista se vuelve a
    /// escribir en el idioma nuevo.
    func choose(_ chosen: Language?) {
        language = chosen
        if let chosen {
            settings.set(chosen.rawValue, forKey: Self.languageKey)
        } else {
            settings.removeObject(forKey: Self.languageKey)
        }
        catalog = Catalog.of(chosen, in: app)
    }

    /// Una cámara por lectura: sus imágenes y sus fallos llevan su identificador.
    private func openCamera(_ ticket: Int64) {
        let listener = CameraListener(
            frame: { [presenter] width, height, luma in
                presenter.frame(ticket, width: width, height: height, luma: luma)
            },
            unavailable: { [presenter, main] in
                main {
                    MainActor.assumeIsolated { presenter.cameraUnavailable(ticket) }
                }
            })
        let opened = cameras(presenter.pixelLimit, listener)
        camera = opened
        opened.start()
    }
}
