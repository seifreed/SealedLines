/// Relleno de los huecos de un texto traducido. Entiende los huecos de los
/// textos de Android (`%1$s`, `%1$d`) y los de la plataforma (`%@`, `%1$@`,
/// `%d`, `%lld`), con posición o sin ella, y `%%`. Un hueco que no entiende o
/// para el que no hay valor se deja escrito tal cual: un texto mal traducido
/// nunca cierra la aplicación.
enum Format {
    private static let lengths: Set<Character> = ["l", "h", "q", "z"]
    private static let conversions: Set<Character> = ["@", "s", "d", "i", "u"]

    static func fill(_ template: String, _ values: [String]) -> String {
        var filled = ""
        var next = 0
        var rest = Substring(template)
        while let percent = rest.firstIndex(of: "%") {
            filled += rest[..<percent]
            rest = rest[rest.index(after: percent)...]
            if rest.first == "%" {
                filled += "%"
                rest = rest.dropFirst()
                continue
            }
            var hole = rest
            var position: Int?
            let digits = hole.prefix(while: \.isASCIIDigit)
            if !digits.isEmpty, hole.dropFirst(digits.count).first == "$", let number = Int(digits) {
                position = number - 1
                hole = hole.dropFirst(digits.count + 1)
            }
            hole = hole.drop(while: lengths.contains)
            let index = position ?? next
            guard let conversion = hole.first, conversions.contains(conversion), values.indices.contains(index)
            else {
                filled += "%"
                continue
            }
            filled += values[index]
            if position == nil {
                next += 1
            }
            rest = hole.dropFirst()
        }
        return filled + rest
    }
}

extension Character {
    fileprivate var isASCIIDigit: Bool {
        isASCII && isNumber
    }
}
