/// Idiomas de la aplicación, los mismos que en el escritorio y en Android:
/// castellano, inglés, catalán, valenciano, euskera, gallego y aranés.
enum Language: String, CaseIterable, Sendable {
    case spanish = "es"
    case english = "en"
    case catalan = "ca"
    case valencian = "ca-ES-valencia"
    case basque = "eu"
    case galician = "gl"
    case aranese = "oc"

    /// Cada idioma se nombra en ese mismo idioma: así se reconoce sin entender
    /// el que está activo. No se traduce.
    var ownName: String {
        switch self {
        case .spanish: "Castellano"
        case .english: "English"
        case .catalan: "Català"
        case .valencian: "Valencià"
        case .basque: "Euskara"
        case .galician: "Galego"
        case .aranese: "Aranés"
        }
    }

    /// Identificador del idioma cuyas reglas de plural sigue este. La plataforma
    /// no trae reglas para el occitano y lo trataría como un idioma sin singular
    /// («1 messatges»): el aranés distingue uno y varios igual que el castellano.
    var pluralRules: String {
        self == .aranese ? Language.spanish.rawValue : rawValue
    }

    /// Idioma con el que el lector de pantalla dice los textos de este cuando
    /// se elige en la aplicación y no es el del sistema. El valenciano se dice
    /// con la voz del catalán. Para el aranés no hay voz: `nil` deja la del
    /// sistema.
    var voice: String? {
        switch self {
        case .valencian: Language.catalan.rawValue
        case .aranese: nil
        default: rawValue
        }
    }

    /// Idioma al que corresponde una etiqueta BCP 47 o el nombre de una carpeta
    /// `.lproj`, con guiones o subrayados y en cualquier caja. El aranés se
    /// ofrece a cualquier occitano y el valenciano solo a la variante
    /// `valencia`; `nil` si no es ninguno de los siete.
    static func of(tag: String) -> Language? {
        let subtags = tag.lowercased().split(whereSeparator: { $0 == "-" || $0 == "_" }).map(String.init)
        guard let language = subtags.first else {
            return nil
        }
        if language == "ca" {
            return subtags.contains("valencia") ? .valencian : .catalan
        }
        // El del valenciano lleva guiones: nunca es el primer tramo de una etiqueta.
        return allCases.first { $0.rawValue == language }
    }

    /// De las carpetas de idioma que trae la aplicación, la de este idioma.
    func folder(among localizations: [String]) -> String? {
        // La coincidencia exacta gana a una variante regional del mismo idioma.
        localizations.first { $0.lowercased() == rawValue.lowercased() }
            ?? localizations.sorted().first { Language.of(tag: $0) == self }
    }

    /// Idiomas que se pueden elegir: los que tienen carpeta, en el orden del selector.
    static func offered(among localizations: [String]) -> [Language] {
        allCases.filter { $0.folder(among: localizations) != nil }
    }
}
