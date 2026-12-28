import Foundation

/// Estado de la aplicación y sus transiciones, sin ninguna clase de la
/// interfaz. Tiene una sola pantalla, la que lo pinta mientras exista.
///
/// Cada petición (abrir un archivo, leer con la cámara, volver al inicio)
/// recibe un identificador nuevo y vacía la sesión del núcleo. Un resultado solo
/// se acepta con el identificador vigente, así que uno atrasado ni cambia la
/// pantalla ni deja nada en el núcleo: todas las llamadas a la sesión del núcleo
/// pasan por un único hilo y el vaciado de la petición nueva va siempre detrás.
///
/// La sesión del núcleo es una por proceso, y los identificadores salen de un
/// contador que es de ella: si una pantalla que se cierra y la que la sustituye
/// tienen cada una su estado, la petición de una deja sin vigencia las de la
/// otra, y la que se cierra no vacía un núcleo que ya atiende a su sucesora.
///
/// Una llamada al núcleo que falla o una respuesta que no se entiende es un
/// rechazo con su código, nunca una entrega comprobada ni un cierre del proceso.
///
/// Salvo `frame`, que se llama en el hilo del núcleo, todo se llama en el hilo
/// principal.
@MainActor
final class Presenter {
    private let worker: CoreWorker
    private let requests: Requests
    private let io: Executor
    private let core: Executor
    private let main: MainExecutor
    private let diagnostics: DiagnosticSink

    private(set) var state = ViewState.home(0, .none)
    private weak var view: PresenterView?

    /// - Parameters:
    ///   - requests: contador de peticiones de la sesión de `engine`
    ///   - io: lecturas de archivos, que pueden tardar
    ///   - core: único hilo que llama al núcleo, en orden
    ///   - main: hilo principal
    init(
        engine: Engine, requests: Requests, io: @escaping Executor, core: @escaping Executor,
        main: @escaping MainExecutor, diagnostics: DiagnosticSink
    ) {
        self.worker = CoreWorker(engine: engine, requests: requests, diagnostics: diagnostics)
        self.requests = requests
        self.io = io
        self.core = core
        self.main = main
        self.diagnostics = diagnostics
    }

    /// La pantalla de este estado: recibe cada cambio desde ahora. Parte del
    /// estado que ya hay, que lee de `state`.
    func attach(_ attached: PresenterView) {
        view = attached
    }

    /// La pantalla se cierra y no vuelve. Si su petición sigue vigente, olvida
    /// el veredicto y vacía el núcleo. Si otra pantalla ha pedido algo después,
    /// el núcleo es de ella, que lo vació al pedirlo: aquí no se toca.
    func close() {
        if current(state.ticket) {
            home()
        }
    }

    /// Inicio: olvida el veredicto y la lectura.
    func home() {
        begin(.none)
    }

    /// Lee y comprueba un archivo; mientras, el inicio avisa de que trabaja.
    func open(_ source: Source) {
        let ticket = begin(.working)
        io { [worker, core, main] in
            let bytes = try? source.read(limit: worker.fileLimit)
            core {
                guard let opened = worker.verify(ticket, bytes) else {
                    return
                }
                main { self.verified(ticket, opened) }
            }
        }
    }

    /// El archivo elegido no llegó a entregarse, o no se va a comprobar: el
    /// inicio lo dice. Es una petición nueva, así que olvida lo que hubiera.
    func fileUnreadable() {
        begin(.fileUnreadable)
    }

    /// Píxeles que el núcleo admite en una imagen de la cámara.
    var pixelLimit: Int {
        worker.pixelLimit
    }

    /// Empieza una lectura con la cámara.
    func scan() {
        show(.scan(next()))
    }

    func cameraDenied() {
        begin(.cameraDenied)
    }

    /// La cámara de la lectura `ticket` no se puede usar.
    func cameraUnavailable(_ ticket: Int64) {
        if current(ticket), state.screen == .scan {
            diagnostics.record(.cameraUnavailable)
            begin(.cameraUnavailable)
        }
    }

    /// Imagen de la cámara de la lectura `ticket`. En el hilo del núcleo.
    nonisolated func frame(_ ticket: Int64, width: Int, height: Int, luma: Data) {
        guard let event = worker.frame(ticket, width: width, height: height, luma: luma) else {
            return
        }
        main { self.scanned(ticket, event) }
    }

    /// La persona escribe o corrige la referencia que le dictan. El resultado
    /// de un cotejo anterior deja de estar a la vista: era de otra referencia.
    func reference(_ typed: String) {
        if state.verified, typed != state.reference {
            show(state.typed(typed))
        }
    }

    /// Coteja la referencia escrita con la del recibo a la vista.
    func compare() {
        guard state.canCompare else {
            return
        }
        let ticket = state.ticket
        let reference = state.reference
        core { [worker, main] in
            guard let result = worker.compare(ticket, reference) else {
                return
            }
            main { self.compared(ticket, reference, result) }
        }
    }

    /// «Atrás»: vuelve al inicio. En el inicio no hay adónde volver y no
    /// cambia nada.
    func back() {
        if state.screen != .home {
            home()
        }
    }

    /// La aplicación deja de estar delante: la lectura con la cámara termina.
    func leave() {
        if state.screen == .scan {
            home()
        }
    }

    private func current(_ ticket: Int64) -> Bool {
        ticket == requests.current()
    }

    /// Petición nueva: invalida las anteriores y vacía el núcleo tras ellas.
    private func next() -> Int64 {
        let ticket = requests.next()
        core { [worker] in worker.reset() }
        return ticket
    }

    @discardableResult
    private func begin(_ notice: ViewState.Notice) -> Int64 {
        let ticket = next()
        show(.home(ticket, notice))
        return ticket
    }

    private func show(_ next: ViewState) {
        state = next
        view?.render(next)
    }

    private func verified(_ ticket: Int64, _ opened: CoreWorker.Opened) {
        guard current(ticket) else {
            return
        }
        switch opened {
        case .unread:
            show(.home(ticket, .fileUnreadable))
        case .report(let report):
            show(state.result(report))
        }
    }

    private func scanned(_ ticket: Int64, _ event: ScanEvent) {
        guard current(ticket), state.screen == .scan else {
            return
        }
        // Solo el envío completo trae veredicto.
        if let report = event.report {
            show(state.result(report))
        } else if !event.sameProgress(state.progress) {
            // La misma trama vista otra vez no trae nada nuevo que pintar ni que anunciar.
            show(state.scanning(event))
        }
    }

    /// El resultado solo vale para la referencia que sigue escrita, que solo
    /// hay con una entrega comprobada a la vista.
    private func compared(_ ticket: Int64, _ reference: String, _ result: Comparison) {
        if current(ticket), state.reference == reference {
            show(state.compared(result))
        }
    }
}

/// Lo que el estado hace en el hilo del núcleo: llamar al verificador si la
/// petición sigue vigente y leer su respuesta. Salvo los límites, solo se usa en
/// ese hilo, y por eso puede guardar qué lectura ya dio su veredicto.
final class CoreWorker: @unchecked Sendable {
    /// Lo que salió de abrir un archivo.
    enum Opened: Sendable {
        /// El archivo no se pudo leer: el núcleo no llegó a verlo.
        case unread
        case report(Report)
    }

    private let engine: Engine
    private let requests: Requests
    private let diagnostics: DiagnosticSink
    /// Lectura que ya dio su veredicto; `nil` si ninguna. Solo en el hilo del núcleo.
    private var finishedScan: Int64?

    init(engine: Engine, requests: Requests, diagnostics: DiagnosticSink) {
        self.engine = engine
        self.requests = requests
        self.diagnostics = diagnostics
    }

    var fileLimit: Int {
        engine.fileLimit()
    }

    var pixelLimit: Int {
        engine.pixelLimit()
    }

    func reset() {
        engine.reset()
    }

    /// Comprueba los bytes si la petición sigue vigente; `nil` si ya no lo está.
    func verify(_ ticket: Int64, _ bytes: Data?) -> Opened? {
        guard ticket == requests.current() else {
            return nil
        }
        guard let bytes else {
            diagnostics.record(.fileReadFailed)
            return .unread
        }
        do {
            return .report(Report.parse(try engine.openFile(bytes)))
        } catch {
            diagnostics.record(.coreOpenFailed)
            return .report(.rejected(BoundaryCode.internal))
        }
    }

    /// Lo que hay que pintar tras una imagen; `nil` si no hay nada nuevo o la
    /// lectura ya no es la vigente o ya terminó.
    func frame(_ ticket: Int64, width: Int, height: Int, luma: Data) -> ScanEvent? {
        guard ticket == requests.current(), ticket != finishedScan else {
            return nil
        }
        let event: ScanEvent
        do {
            event = ScanEvent.parse(try engine.scanFrame(width: width, height: height, luma: luma))
        } catch {
            diagnostics.record(.coreScanFailed)
            event = .complete(.rejected(BoundaryCode.internal))
        }
        if event.status == .complete {
            // El veredicto ya está en el núcleo: no se analiza ninguna imagen más.
            finishedScan = ticket
        }
        return event.status == .idle ? nil : event
    }

    /// Coteja si la petición sigue vigente; `nil` si ya no lo está.
    func compare(_ ticket: Int64, _ reference: String) -> Comparison? {
        guard ticket == requests.current() else {
            return nil
        }
        do {
            return Comparison.parse(try engine.compare(reference))
        } catch {
            diagnostics.record(.coreCompareFailed)
            return .failed(BoundaryCode.internal)
        }
    }
}
