import Foundation

/// Los textos de la aplicación, leídos de sus carpetas de idioma
/// (`Resources/Localization/`, que Xcode compila a una carpeta `.lproj` por
/// idioma).
struct BundleCatalogs: Catalogs {
    /// La aplicación, o en las pruebas el paquete que hace de ella.
    let app: Bundle

    init(app: Bundle = .main) {
        self.app = app
    }

    /// Carpetas de idioma que la aplicación trae de verdad, con sus textos. El
    /// sistema cuenta además como idioma la región de desarrollo, tenga carpeta
    /// o no: aquí solo cuentan las que existen.
    var folders: [String] {
        (app.urls(forResourcesWithExtension: "lproj", subdirectory: nil) ?? [])
            .filter { folder in
                ["strings", "stringsdict"].contains { kind in
                    FileManager.default.fileExists(atPath: folder.appendingPathComponent("Localizable.\(kind)").path)
                }
            }
            .map { $0.deletingPathExtension().lastPathComponent }
            .sorted()
    }

    var languages: [Language] {
        Language.offered(among: folders)
    }

    func catalog(_ language: Language?) -> Catalog {
        guard let language, let bundle = bundle(of: language) else {
            // El sistema elige la carpeta; las reglas de plural son las de ese idioma.
            let chosen = app.preferredLocalizations.first.flatMap(Language.of(tag:))
            return Self.catalog(nil, in: app, locale: chosen.map(Self.pluralLocale) ?? .current)
        }
        return Self.catalog(language, in: bundle, locale: Self.pluralLocale(language))
    }

    /// La carpeta de ese idioma, si la aplicación la trae.
    func bundle(of language: Language) -> Bundle? {
        language.folder(among: folders)
            .flatMap { app.path(forResource: $0, ofType: "lproj") }
            .flatMap(Bundle.init(path:))
    }

    private static func catalog(_ language: Language?, in bundle: Bundle, locale: Locale) -> Catalog {
        Catalog(language: language, locale: locale) { key in
            bundle.localizedString(forKey: key, value: nil, table: nil)
        }
    }

    private static func pluralLocale(_ language: Language) -> Locale {
        Locale(identifier: language.pluralRules)
    }
}

/// La etiqueta del idioma elegido, en los ajustes de la aplicación. Es lo único
/// que la aplicación guarda.
struct StoredLanguage: LanguageMemory {
    /// Clave con la que se guarda.
    static let key = "language"

    let defaults: UserDefaults

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    func remembered() -> String? {
        defaults.string(forKey: Self.key)
    }

    func remember(_ tag: String?) {
        if let tag {
            defaults.set(tag, forKey: Self.key)
        } else {
            defaults.removeObject(forKey: Self.key)
        }
    }
}
