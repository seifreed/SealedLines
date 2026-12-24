import Foundation

/// Los textos de la aplicación en un idioma. Las claves son las de Android. De
/// dónde salen (los archivos de idioma de `Resources/Localization/`) lo sabe
/// quien implementa `Catalogs`; aquí solo se rellenan y se componen.
struct Catalog {
    /// Hueco del alias al componer el rótulo de una posición; ningún texto de
    /// la aplicación lo trae.
    private static let hole = "\u{0}"

    /// Idioma elegido en la aplicación del que salen los textos; `nil` si los
    /// elige el sistema.
    let language: Language?
    /// Idioma cuyas reglas de plural se aplican.
    let locale: Locale
    /// El texto de una clave en este idioma; la propia clave si falta.
    let lookup: (String) -> String

    func text(_ key: TextKey) -> String {
        lookup(key.rawValue)
    }

    /// El texto con sus huecos rellenos, en orden.
    func text(_ key: TextKey, _ values: String...) -> String {
        Format.fill(text(key), values)
    }

    func text(_ phrase: Phrase) -> String {
        Format.fill(text(phrase.key), phrase.values)
    }

    /// El texto que corresponde a esa cantidad, con la cantidad escrita.
    func plural(_ key: TextKey, _ count: Int) -> String {
        let template = text(key)
        // Las reglas de plural de cada idioma las aplica la plataforma.
        if template.contains("#@") {
            return String(format: template, locale: locale, count)
        }
        return Format.fill(template, [String(count)])
    }

    /// Cómo se dice a quien no lo ve un carácter señalado, a partir de su código.
    func marked(_ code: String) -> String {
        text(.markedCharacter, code)
    }

    /// Cuántas posiciones del recibo están a la vista y cuántas siguen privadas.
    func summary(_ report: Report) -> String {
        text(.linesSummary, plural(.linesSummaryRevealed, report.revealed), plural(.linesSummaryPrivate, report.hidden))
    }

    /// Rótulo de una posición privada.
    func label(private position: Int) -> String {
        text(.linePrivate, String(position))
    }

    /// Rótulo de una posición revelada, con el alias en su sitio. Se compone
    /// alrededor de un hueco, para saber dónde cae el alias sin buscarlo en un
    /// texto que puede repetirlo. Si la traducción no deja sitio para el alias,
    /// va detrás: nunca se pierde.
    func label(revealed position: Int, alias: [Segment]) -> Shown {
        let frame = text(.lineRevealed, String(position), Self.hole)
        let shown = Shown.of(alias, named: marked)
        guard let gap = frame.range(of: Self.hole) else {
            return shown.within(before: frame + " ", after: "")
        }
        return shown.within(before: String(frame[..<gap.lowerBound]), after: String(frame[gap.upperBound...]))
    }

    /// Idioma con el que el lector de pantalla debe decir estos textos; `nil`
    /// para el del sistema.
    var voice: String? {
        language?.voice
    }
}

/// Los textos que trae la aplicación, por idioma.
protocol Catalogs {
    /// Idiomas que se pueden elegir: los que la aplicación trae, en el orden
    /// del selector.
    var languages: [Language] { get }

    /// Los textos de `language` si la aplicación los trae; si no, los que elige
    /// el sistema.
    func catalog(_ language: Language?) -> Catalog
}

/// Lo único que la aplicación recuerda de un uso a otro: la etiqueta del idioma
/// elegido. No es contenido.
protocol LanguageMemory {
    /// Etiqueta recordada; `nil` si se sigue el idioma del sistema.
    func remembered() -> String?

    /// Recuerda esa etiqueta, u olvida la que hubiera con `nil`.
    func remember(_ tag: String?)
}
