/// Todo lo que la pantalla enseña en un momento dado. Inmutable: cada cambio es
/// un estado nuevo, y pintarlo dos veces da el mismo resultado.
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
    let notice: Notice
    /// Último progreso de la lectura con la cámara.
    let progress: ScanEvent
    /// Veredicto a la vista; `nil` fuera de la pantalla de veredicto.
    let report: Report?
    /// Referencia que la persona tiene escrita para cotejar. Solo en memoria:
    /// se olvida con el veredicto.
    let reference: String
    /// Resultado de cotejar `reference`, no otra anterior.
    let comparison: Comparison

    static func home(_ ticket: Int64, _ notice: Notice) -> ViewState {
        ViewState(
            ticket: ticket, screen: .home, notice: notice, progress: .waiting, report: nil, reference: "",
            comparison: .none)
    }

    static func scan(_ ticket: Int64) -> ViewState {
        ViewState(
            ticket: ticket, screen: .scan, notice: .none, progress: .waiting, report: nil, reference: "",
            comparison: .none)
    }

    /// La misma lectura con otro progreso.
    func scanning(_ event: ScanEvent) -> ViewState {
        ViewState(
            ticket: ticket, screen: .scan, notice: .none, progress: event, report: nil, reference: "",
            comparison: .none)
    }

    /// El veredicto de la misma petición.
    func result(_ verdict: Report) -> ViewState {
        ViewState(
            ticket: ticket, screen: .result, notice: .none, progress: .waiting, report: verdict, reference: "",
            comparison: .none)
    }

    /// El mismo veredicto con otra referencia escrita y, por tanto, sin cotejar.
    func typed(_ typed: String) -> ViewState {
        ViewState(
            ticket: ticket, screen: .result, notice: .none, progress: progress, report: report, reference: typed,
            comparison: .none)
    }

    /// El mismo veredicto con el resultado de cotejar la referencia escrita.
    func compared(_ result: Comparison) -> ViewState {
        ViewState(
            ticket: ticket, screen: .result, notice: .none, progress: progress, report: report,
            reference: reference, comparison: result)
    }

    /// Hay una entrega comprobada a la vista: lo único que se puede cotejar.
    var verified: Bool {
        screen == .result && report?.status == .verified
    }
}
