/// Relleno de los huecos de un texto traducido. Entiende los huecos de los
/// textos de Android (`%1$s`, `%1$d`) y los de la plataforma (`%@`, `%1$@`,
/// `%d`, `%lld`), con posición o sin ella, y `%%`: los que escriben los
/// catálogos, y ninguno más. Un hueco que no entiende o para el que no hay
/// valor se deja escrito tal cual: un texto mal traducido nunca cierra la
/// aplicación.
enum Format {
    /// La única longitud que llevan los huecos de los catálogos: `%ld`, `%lld`.
    private static let length: Character = "l"
    private static let conversions: Set<Character> = ["@", "s", "d"]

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
            // Solo las cifras ASCII son un número para `Int`: sin cifras, o con otras, no hay posición.
            let digits = hole.prefix(while: \.isNumber)
            if hole.dropFirst(digits.count).first == "$", let number = Int(digits) {
                position = number - 1
                hole = hole.dropFirst(digits.count + 1)
            }
            hole = hole.drop { $0 == length }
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
