import Foundation
import Observation

/// Lo que une el estado con la pantalla: recibe cada `ViewState` del
/// `Presenter` y lo publica para que la vista lo pinte, enciende la cámara solo
/// con la lectura delante (`CameraGate`) y lleva al `Presenter` lo que hace la
/// persona. No decide nada ni guarda estado propio, salvo la cámara y el idioma
/// elegido.
@MainActor
@Observable
final class Shell: PresenterView {
    private(set) var state: ViewState
    /// Cámara de la lectura en curso; `nil` si no se está leyendo.
    private(set) var camera: Camera?
    private(set) var catalog: Catalog
    /// Idioma elegido en la aplicación; `nil` para seguir el del sistema.
    private(set) var language: Language?
    /// Idiomas que se pueden elegir: los que la aplicación trae.
    let languages: [Language]

    @ObservationIgnored private let presenter: Presenter
    @ObservationIgnored private let scanRequest: ScanRequest
    @ObservationIgnored private let cameras: CameraFactory
    @ObservationIgnored private let documents: Documents
    @ObservationIgnored private let catalogs: Catalogs
    @ObservationIgnored private let memory: LanguageMemory
    @ObservationIgnored private let clipboard: Clipboard
    @ObservationIgnored private let main: MainExecutor
    @ObservationIgnored private var gate = CameraGate()
    @ObservationIgnored private var foreground = false

    /// - Parameters:
    ///   - cameras: crea la cámara de cada lectura
    ///   - documents: los documentos que se abren y las copias que deja el sistema
    ///   - catalogs: los textos que trae la aplicación
    ///   - memory: dónde se recuerda el idioma elegido
    ///   - clipboard: dónde va lo que la persona copia de un texto revelado
    ///   - main: hilo principal
    init(
        presenter: Presenter, access: CameraAccess, cameras: @escaping CameraFactory, documents: Documents,
        catalogs: Catalogs, memory: LanguageMemory, clipboard: Clipboard, main: @escaping MainExecutor
    ) {
        self.presenter = presenter
        self.scanRequest = ScanRequest(access: access, presenter: presenter)
        self.cameras = cameras
        self.documents = documents
        self.catalogs = catalogs
        self.memory = memory
        self.clipboard = clipboard
        self.main = main
        self.state = presenter.state
        let offered = catalogs.languages
        let chosen = memory.remembered()
            .flatMap(Language.init(rawValue:))
            .flatMap { offered.contains($0) ? $0 : nil }
        self.languages = offered
        self.language = chosen
        self.catalog = catalogs.catalog(chosen)
        presenter.attach(self)
    }

    func render(_ next: ViewState) {
        // La cámara se suelta antes de retirar su imagen de la pantalla.
        if gate.release(next, foreground: foreground) {
            camera?.stop()
            camera = nil
        }
        // Un estado igual al que hay no avisa a nadie: lo decide la observación.
        state = next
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

    /// La pantalla se cierra y no vuelve: deja de estar delante, así que suelta
    /// la cámara aunque la lectura siga en su estado. Sigue en él cuando otra
    /// pantalla ha pedido algo después y `Presenter.close` no toca nada.
    func close() {
        foreground = false
        presenter.close()
        render(presenter.state)
    }

    // MARK: - Lo que hace la persona

    /// Lo que contesta el selector de documentos: el archivo elegido, o que no
    /// pudo entregarlo, que se dice en vez de no hacer nada.
    func chosen(_ answer: Result<URL, any Error>) {
        switch answer {
        case .success(let url):
            open(url)
        case .failure:
            presenter.fileUnreadable()
        }
    }

    private func open(_ url: URL) {
        presenter.open(documents.source(url))
    }

    /// Lo que entrega otra aplicación con «Abrir con» o «Compartir».
    func deliver(_ urls: [URL]) {
        switch Delivery.of(urls) {
        case .nothing:
            break
        case .open(let url):
            open(url)
        case .refuse(let all):
            documents.discard(all)
            presenter.fileUnreadable()
        }
    }

    /// Arranque de la pantalla, con lo que el sistema entrega al abrirla. Antes
    /// de nada se borran las copias que quedaran de un uso anterior.
    func launch(delivered urls: [URL]) {
        documents.sweep(keeping: urls)
        deliver(urls)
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

    func back() {
        presenter.back()
    }

    /// La persona copia un trozo de un texto revelado.
    func copy(_ text: String) {
        clipboard.copy(text)
    }

    /// Cambia el idioma de la aplicación; `nil` vuelve al del sistema. Como el
    /// estado guarda códigos y no textos, un veredicto a la vista se vuelve a
    /// escribir en el idioma nuevo.
    func choose(_ chosen: Language?) {
        language = chosen
        memory.remember(chosen?.rawValue)
        catalog = catalogs.catalog(chosen)
    }

    /// Una cámara por lectura: sus imágenes y sus fallos llevan su identificador.
    private func openCamera(_ ticket: Int64) {
        let listener = CameraListener(
            frame: { [presenter] width, height, luma in
                presenter.frame(ticket, width: width, height: height, luma: luma)
            },
            unavailable: { [presenter, main] in
                main { presenter.cameraUnavailable(ticket) }
            })
        let opened = cameras(presenter.pixelLimit, listener)
        camera = opened
        opened.start()
    }
}
