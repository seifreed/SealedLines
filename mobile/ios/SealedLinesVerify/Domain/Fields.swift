import Foundation

/// La respuesta del núcleo no es la que esta aplicación sabe leer.
struct Unreadable: Error, Equatable {}

/// Lectura estricta de un objeto JSON del núcleo: solo los campos esperados y
/// cada uno con su tipo. Nada se convierte ni se sustituye por un valor por
/// defecto; lo que no encaja es `Unreadable`.
struct Fields {
    private let json: [String: Any]

    /// El objeto, si lo es.
    init(_ value: Any?) throws(Unreadable) {
        guard let object = value as? [String: Any] else {
            throw Unreadable()
        }
        json = object
    }

    /// El objeto escrito en `text`. Solo JSON estricto y con un objeto en la raíz.
    static func parse(_ text: String?) throws(Unreadable) -> Fields {
        guard let text, let parsed = try? JSONSerialization.jsonObject(with: Data(text.utf8)) else {
            throw Unreadable()
        }
        return try Fields(parsed)
    }

    /// Falla si el objeto trae algún campo que no esté en `known`.
    func only(_ known: String...) throws(Unreadable) {
        for key in json.keys where !known.contains(key) {
            throw Unreadable()
        }
    }

    func has(_ key: String) -> Bool {
        json[key] != nil
    }

    /// Texto obligatorio; puede estar vacío.
    func text(_ key: String) throws(Unreadable) -> String {
        // Un número o un booleano no son texto, aunque Foundation sepa convertirlos.
        guard let value = json[key], !(value is NSNumber), let text = value as? String else {
            throw Unreadable()
        }
        return text
    }

    /// Texto obligatorio y no vacío: un código, una clase o una referencia.
    func name(_ key: String) throws(Unreadable) -> String {
        let value = try text(key)
        guard !value.isEmpty else {
            throw Unreadable()
        }
        return value
    }

    /// Entero obligatorio, sin decimales, sin comillas y que no es un booleano.
    func integer(_ key: String) throws(Unreadable) -> Int {
        guard let number = json[key] as? NSNumber,
            CFGetTypeID(number) != CFBooleanGetTypeID(),
            !CFNumberIsFloatType(number),
            let value = Int32(exactly: number.int64Value)
        else {
            throw Unreadable()
        }
        return Int(value)
    }

    /// Objeto obligatorio.
    func object(_ key: String) throws(Unreadable) -> Fields {
        try Fields(json[key])
    }

    /// Lista obligatoria.
    func list(_ key: String) throws(Unreadable) -> [Any] {
        guard let value = json[key] as? [Any] else {
            throw Unreadable()
        }
        return value
    }
}
