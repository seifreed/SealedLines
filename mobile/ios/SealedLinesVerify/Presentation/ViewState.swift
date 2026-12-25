import Foundation

/// Todo lo que la pantalla enseña en un momento dado. Fuera de este archivo es
/// inmutable: cada cambio es un estado nuevo, y pintarlo dos veces da el mismo
/// resultado.
struct ViewState: Equatable, Sendable {
    enum Screen: Equatable, Sendable {
        case home
        case scan
        case result
    }

    /// Aviso de la pantalla de inicio.
    enum Notice: Equatable, Sendable {
        case none
        case working
        case fileUnreadable
        case cameraDenied
        case cameraUnavailable
    }

    /// Petición a la que pertenece el estado. Un resultado del núcleo solo se
    /// acepta si llega con el identificador de la petición vigente.
    let ticket: Int64
    let screen: Screen
    private(set) var notice = Notice.none
    /// Último progreso de la lectura con la cámara.
    private(set) var progress = ScanEvent.waiting
    /// Veredicto a la vista; `nil` fuera de la pantalla de veredicto.
    private(set) var report: Report?
    /// Referencia que la persona tiene escrita para cotejar. Solo en memoria:
    /// se olvida con el veredicto.
    private(set) var reference = ""
    /// Resultado de cotejar `reference`, no otra anterior.
    private(set) var comparison = Comparison.none
    /// Cotejos hechos con este veredicto a la vista. Cotejar otra vez la misma
    /// referencia da el mismo resultado, pero es una respuesta nueva: con este
    /// número la pantalla la distingue de la anterior y la vuelve a anunciar.
    private(set) var comparisons = 0

    private init(_ ticket: Int64, _ screen: Screen) {
        self.ticket = ticket
        self.screen = screen
    }

    static func home(_ ticket: Int64, _ notice: Notice) -> ViewState {
        var next = ViewState(ticket, .home)
        next.notice = notice
        return next
    }

    static func scan(_ ticket: Int64) -> ViewState {
        ViewState(ticket, .scan)
    }

    /// La misma lectura con otro progreso.
    func scanning(_ event: ScanEvent) -> ViewState {
        var next = ViewState(ticket, .scan)
        next.progress = event
        return next
    }

    /// El veredicto de la misma petición.
    func result(_ verdict: Report) -> ViewState {
        var next = ViewState(ticket, .result)
        next.report = verdict
        return next
    }

    /// El mismo veredicto con otra referencia escrita y, por tanto, sin cotejar.
    func typed(_ typed: String) -> ViewState {
        var next = self
        next.reference = typed
        next.comparison = .none
        return next
    }

    /// El mismo veredicto con el resultado de cotejar la referencia escrita.
    func compared(_ result: Comparison) -> ViewState {
        var next = self
        next.comparison = result
        next.comparisons += 1
        return next
    }

    /// Hay una entrega comprobada a la vista: lo único que se puede cotejar.
    /// Solo la pantalla de veredicto lleva uno.
    var verified: Bool {
        report?.status == .verified
    }

    /// Hay una entrega comprobada y una referencia escrita que cotejar con ella.
    var canCompare: Bool {
        verified && !reference.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }
}
