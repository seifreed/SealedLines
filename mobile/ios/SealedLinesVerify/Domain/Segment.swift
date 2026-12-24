/// Trozo de un texto revelado, como lo entrega el núcleo: texto que se ve tal
/// cual o el código de un carácter señalado, que no se ve o que cambia el orden
/// de lectura. El carácter señalado no llega nunca a esta aplicación; solo su
/// código.
enum Segment: Equatable, Sendable {
    /// Texto que se ve tal cual.
    case text(String)
    /// Código del carácter señalado, como `U+202E`.
    case code(String)

    /// Los trozos de un texto, en orden; ninguno si el texto está vacío. Cada
    /// uno trae exactamente una de las dos claves. Un trozo de texto vacío o con
    /// un carácter que el núcleo debía haber señalado no se entiende: pintarlo
    /// enseñaría un mensaje distinto del que se lee.
    static func read(_ array: [Any]) throws(Unreadable) -> [Segment] {
        var segments: [Segment] = []
        for item in array {
            let segment = try Fields(item)
            try segment.only("text", "code")
            guard segment.has("text") != segment.has("code") else {
                throw Unreadable()
            }
            segments.append(segment.has("code") ? try code(segment) : try text(segment))
        }
        return segments
    }

    private static func code(_ segment: Fields) throws(Unreadable) -> Segment {
        let code = try segment.text("code")
        guard isCode(code) else {
            throw Unreadable()
        }
        return .code(code)
    }

    private static func text(_ segment: Fields) throws(Unreadable) -> Segment {
        let text = try segment.name("text")
        guard !text.unicodeScalars.contains(where: mustBeMarked) else {
            throw Unreadable()
        }
        return .text(text)
    }

    /// `U+` y de cuatro a seis cifras hexadecimales en mayúsculas.
    static func isCode(_ code: String) -> Bool {
        let scalars = Array(code.unicodeScalars)
        guard scalars.count >= 6, scalars.count <= 8, scalars[0] == "U", scalars[1] == "+" else {
            return false
        }
        return scalars.dropFirst(2).allSatisfy { ("0"..."9").contains($0) || ("A"..."F").contains($0) }
    }

    /// El mismo conjunto que señala el núcleo (`contracts/shown-text.json`):
    /// controles salvo el salto de línea y el tabulador, la marca árabe,
    /// espacios de ancho cero, marcas, inversiones y aislantes de dirección,
    /// separadores de línea Unicode, operadores invisibles y la marca de orden
    /// de bytes.
    static func mustBeMarked(_ scalar: Unicode.Scalar) -> Bool {
        switch scalar.value {
        case 0x0A, 0x09:
            false
        case 0x00...0x1F, 0x7F...0x9F, 0x061C, 0x200B...0x200F, 0x2028...0x202E, 0x2060...0x2069, 0xFEFF:
            true
        default:
            false
        }
    }
}
