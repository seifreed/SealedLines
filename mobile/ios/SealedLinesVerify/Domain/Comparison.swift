/// Resultado de cotejar la referencia dictada por la fuente.
struct Comparison: Equatable, Sendable {
    enum Status: Equatable, Sendable {
        /// Todavía no se ha cotejado nada.
        case none
        case matched
        case mismatch
        /// No hay ningún recibo comprobado con el que cotejar.
        case unavailable
        /// El cotejo no se pudo hacer o su respuesta no se entiende.
        case failed
    }

    static let none = Comparison(status: .none, code: "")

    let status: Status
    /// Código del rechazo si las referencias difieren o el cotejo falla; si no, vacío.
    let code: String

    /// Cotejo que no se pudo hacer, con el código de su motivo.
    static func failed(_ code: String) -> Comparison {
        Comparison(status: .failed, code: code)
    }

    /// Respuesta del núcleo ya leída; la que no se entiende nunca es una coincidencia.
    static func parse(_ json: String?) -> Comparison {
        do {
            return try read(Fields.parse(json))
        } catch {
            return failed(Report.unreadable)
        }
    }

    private static func read(_ compared: Fields) throws(Unreadable) -> Comparison {
        switch try compared.text("status") {
        case "matched":
            try compared.only("status")
            return Comparison(status: .matched, code: "")
        case "mismatch":
            try compared.only("status", "code")
            return Comparison(status: .mismatch, code: try compared.name("code"))
        case "unavailable":
            try compared.only("status")
            return Comparison(status: .unavailable, code: "")
        case "rejected":
            // La frontera del núcleo no pudo cotejar: nunca es una coincidencia.
            return failed(try Report.boundaryFailure(compared).code)
        default:
            throw Unreadable()
        }
    }
}
