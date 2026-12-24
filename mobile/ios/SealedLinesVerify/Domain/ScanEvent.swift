/// Lo que el núcleo dice de una imagen de la cámara.
struct ScanEvent: Equatable, Sendable {
    enum Status: Equatable, Sendable {
        /// Imagen sin códigos, o lectura recién abierta.
        case idle
        /// Faltan tramas.
        case partial
        /// Código que no sirve; la lectura sigue.
        case notice
        /// Envío completo, con su veredicto.
        case complete
    }

    static let waiting = ScanEvent(status: .idle, received: 0, total: 0, code: "", report: nil)

    let status: Status
    let received: Int
    let total: Int
    /// Código del aviso; vacío en otro caso.
    let code: String
    /// Veredicto del envío completo; `nil` en otro caso.
    let report: Report?

    /// Veredicto con el que termina la lectura.
    static func complete(_ report: Report) -> ScanEvent {
        ScanEvent(status: .complete, received: 0, total: 0, code: "", report: report)
    }

    /// Respuesta del núcleo ya leída. La que no se entiende termina la lectura
    /// con un rechazo: seguir esperando escondería el fallo.
    static func parse(_ json: String?) -> ScanEvent {
        do {
            return try read(Fields.parse(json))
        } catch {
            return complete(.rejected(BoundaryCode.unreadable))
        }
    }

    private static func read(_ scan: Fields) throws(Unreadable) -> ScanEvent {
        switch try scan.text("status") {
        case "idle":
            try scan.only("status")
            return waiting
        case "partial":
            try scan.only("status", "received", "total")
            let received = try scan.integer("received")
            let total = try scan.integer("total")
            guard received >= 0, received <= total else {
                throw Unreadable()
            }
            return ScanEvent(status: .partial, received: received, total: total, code: "", report: nil)
        case "notice":
            try scan.only("status", "code")
            return ScanEvent(status: .notice, received: 0, total: 0, code: try scan.name("code"), report: nil)
        case "complete":
            try scan.only("status", "report")
            return complete(try Report.read(scan.object("report")))
        case "rejected":
            // La frontera del núcleo contesta así a una entrada que no admite o
            // a un fallo suyo: la lectura termina con ese rechazo.
            return complete(.rejected(try BoundaryCode.failure(scan)))
        default:
            throw Unreadable()
        }
    }

    /// El mismo progreso o aviso: pintarlo otra vez no cambia nada.
    func sameProgress(_ other: ScanEvent) -> Bool {
        status == other.status && received == other.received && total == other.total && code == other.code
    }
}
