import Foundation

/// Los textos de la aplicación en un idioma. Las claves son las de Android; los
/// archivos de idioma están en `Resources/Localization/`.
struct Catalog {
    /// Carpeta de idioma de la que salen los textos, o la aplicación entera
    /// para seguir el idioma del sistema.
    let bundle: Bundle
    /// Idioma cuyas reglas de plural se aplican.
    let locale: Locale

    /// Carpetas de idioma que la aplicación trae de verdad, con sus textos. El
    /// sistema cuenta además como idioma la región de desarrollo, tenga carpeta
    /// o no: aquí solo cuentan las que existen.
    static func folders(in app: Bundle = .main) -> [String] {
        (app.urls(forResourcesWithExtension: "lproj", subdirectory: nil) ?? [])
            .filter { folder in
                ["strings", "stringsdict"].contains { kind in
                    FileManager.default.fileExists(atPath: folder.appendingPathComponent("Localizable.\(kind)").path)
                }
            }
            .map { $0.deletingPathExtension().lastPathComponent }
            .sorted()
    }

    /// Los textos de `language` si la aplicación los trae; si no, los del sistema.
    static func of(_ language: Language?, in app: Bundle = .main) -> Catalog {
        guard let language,
            let folder = language.folder(among: folders(in: app)),
            let path = app.path(forResource: folder, ofType: "lproj"),
            let bundle = Bundle(path: path)
        else {
            // El sistema elige la carpeta; las reglas de plural son las de ese idioma.
            let chosen = app.preferredLocalizations.first.flatMap(Language.of(tag:))
            return Catalog(bundle: app, locale: chosen?.pluralLocale ?? .current)
        }
        return Catalog(bundle: bundle, locale: language.pluralLocale)
    }

    func text(_ key: TextKey) -> String {
        bundle.localizedString(forKey: key.rawValue, value: nil, table: nil)
    }

    /// El texto con sus huecos rellenos, en orden.
    func text(_ key: TextKey, _ values: String...) -> String {
        Format.fill(text(key), values)
    }

    /// El texto que corresponde a esa cantidad, con la cantidad escrita.
    func plural(_ key: TextKey, _ count: Int) -> String {
        let template = text(key)
        // Las reglas de plural de cada idioma las aplica la plataforma.
        if template.contains("%#@") {
            return String(format: template, locale: locale, count)
        }
        return Format.fill(template, [String(count)])
    }

    /// Cómo se dice a quien no lo ve un carácter señalado, a partir de su código.
    func marked(_ code: String) -> String {
        text(.markedCharacter, code)
    }
}

extension Language {
    var pluralLocale: Locale {
        Locale(identifier: pluralRules)
    }
}
