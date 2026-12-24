/// Veredicto del núcleo sobre un archivo de intercambio, ya leído de su JSON.
/// Lo que no se entiende es un rechazo, nunca una entrega comprobada.
struct Report: Equatable, Sendable {
    enum Status: Equatable, Sendable {
        case verified
        case unsupported
        case rejected
    }

    /// Código con el que el núcleo avisa de que no pudo escribir su respuesta.
    static let `internal` = "MOBILE_INTERNAL"

    /// Código propio de esta aplicación: la respuesta del núcleo no se entiende
    /// entera. Nunca lo envía el núcleo.
    static let unreadable = "MOBILE_UNREADABLE"

    /// Una posición del recibo: revelada, con alias y texto, o privada. Alias y
    /// texto son trozos (`Segment`), nunca una cadena que pintar tal cual.
    struct Line: Equatable, Sendable {
        /// Alias y texto de una posición revelada.
        struct Content: Equatable, Sendable {
            let alias: [Segment]
            let text: [Segment]
        }

        let position: Int
        /// `nil` en una posición privada.
        let content: Content?

        var revealed: Bool {
            content != nil
        }
    }

    let status: Status
    /// Referencia del recibo; vacía si no está comprobado.
    let receiptId: String
    /// Todas las posiciones del recibo comprobado, en orden.
    let lines: [Line]
    /// Código del rechazo; vacío en otro caso.
    let code: String
    /// Clase del archivo que no es una entrega inicial; vacía en otro caso.
    let kind: String

    static func rejected(_ code: String) -> Report {
        Report(status: .rejected, receiptId: "", lines: [], code: code, kind: "")
    }

    /// Respuesta del núcleo ya leída; lo que no se entiende entero es un rechazo.
    static func parse(_ json: String?) -> Report {
        do {
            return try read(Fields.parse(json))
        } catch {
            return rejected(unreadable)
        }
    }

    static func read(_ fields: Fields) throws(Unreadable) -> Report {
        switch try fields.text("status") {
        case "verified":
            try fields.only("status", "receiptId", "lines")
            return Report(
                status: .verified,
                receiptId: try fields.name("receiptId"),
                lines: try lines(fields.list("lines")),
                code: "",
                kind: "")
        case "unsupported":
            try fields.only("status", "kind")
            return Report(
                status: .unsupported, receiptId: "", lines: [], code: "", kind: try fields.name("kind"))
        case "rejected":
            try fields.only("status", "code")
            return rejected(try fields.name("code"))
        default:
            throw Unreadable()
        }
    }

    /// Rechazo con el que la frontera del núcleo contesta, en cualquiera de sus
    /// funciones, a una entrada que no admite o a un fallo interno. Fuera de un
    /// veredicto solo se entiende con ese código: lo demás no es una respuesta
    /// de la lectura ni del cotejo.
    static func boundaryFailure(_ fields: Fields) throws(Unreadable) -> Report {
        try fields.only("status", "code")
        guard try fields.text("status") == "rejected", try fields.name("code") == `internal` else {
            throw Unreadable()
        }
        return rejected(`internal`)
    }

    /// Todas las posiciones del recibo, de la 1 en adelante y sin saltos, como
    /// las escribe el núcleo. Una sola que no se entienda invalida el informe:
    /// saltársela enseñaría como comprobado un recibo distinto del firmado.
    private static func lines(_ array: [Any]) throws(Unreadable) -> [Line] {
        guard !array.isEmpty else {
            throw Unreadable()
        }
        var lines: [Line] = []
        for (index, item) in array.enumerated() {
            let line = try Fields(item)
            try line.only("position", "alias", "text")
            guard try line.integer("position") == index + 1 else {
                throw Unreadable()
            }
            // Revelada trae alias y texto; privada, ninguno de los dos.
            let revealed = line.has("alias") || line.has("text")
            let content =
                revealed
                ? Line.Content(
                    alias: try Segment.read(line.list("alias")),
                    text: try Segment.read(line.list("text")))
                : nil
            lines.append(Line(position: index + 1, content: content))
        }
        return lines
    }

    /// Posiciones con el mensaje a la vista.
    var revealed: Int {
        lines.count(where: \.revealed)
    }

    /// Posiciones que siguen privadas.
    var hidden: Int {
        lines.count - revealed
    }
}
