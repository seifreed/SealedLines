/// Un texto revelado tal como se pinta: los trozos seguidos, con cada carácter
/// señalado escrito por su código entre corchetes, como `[U+202E]`, y dónde cae
/// cada código para resaltarlo. Es lo único que llega a una vista, así que lo
/// que se selecciona o se copia tampoco puede traer el carácter.
struct Shown: Equatable, Sendable {
    /// Aislante de izquierda a derecha y su cierre. Rodean cada código al
    /// pintarlo, para que el texto de alrededor no lo recoloque ni lo invierta.
    /// Ningún texto del núcleo los trae: son caracteres que él señala.
    static let isolateStart: Character = "\u{2066}"
    static let isolateEnd: Character = "\u{2069}"

    /// Lo que se lee y lo que se copia.
    let text: String
    /// Lo mismo con cada código dicho con palabras, para quien no lo ve.
    let spoken: String
    /// Lo que se pinta: `text` con cada código entre aislantes de dirección.
    let painted: String
    /// Dónde cae cada código en `painted`, sin sus aislantes, en unidades UTF-16.
    let marks: [Range<Int>]

    /// - Parameter named: cómo se dice un carácter señalado a partir de su código
    static func of(_ segments: [Segment], named: (String) -> String) -> Shown {
        var text = ""
        var spoken = ""
        var painted = ""
        var marks: [Range<Int>] = []
        for segment in segments {
            switch segment {
            case .text(let visible):
                text += visible
                spoken += visible
                painted += visible
            case .code(let code):
                let written = "[\(code)]"
                text += written
                spoken += named(code)
                painted.append(isolateStart)
                let start = painted.utf16.count
                painted += written
                marks.append(start..<painted.utf16.count)
                painted.append(isolateEnd)
            }
        }
        return Shown(text: text, spoken: spoken, painted: painted, marks: marks)
    }

    /// El mismo texto dentro de un rótulo, entre `before` y `after`.
    func within(before: String, after: String) -> Shown {
        let moved = before.utf16.count
        return Shown(
            text: before + text + after,
            spoken: before + spoken + after,
            painted: before + painted + after,
            marks: marks.map { ($0.lowerBound + moved)..<($0.upperBound + moved) })
    }

    /// Lo que va al portapapeles cuando se copia un trozo de `painted`: el
    /// mismo trozo sin los aislantes que solo sirven para pintar.
    static func copied(_ selection: String) -> String {
        selection.filter { $0 != isolateStart && $0 != isolateEnd }
    }
}
