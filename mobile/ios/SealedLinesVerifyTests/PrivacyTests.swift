import Foundation
import Testing

@testable import SealedLinesVerify

/// Lo que la aplicación compilada declara al sistema: único permiso la cámara,
/// sin red, sin segundo plano y sin esquemas de URL.
@Suite("Declaraciones de la aplicación")
struct PrivacyTests {
    private let info = Bundle.main.infoDictionary ?? [:]

    @Test func theOnlyPermissionIsTheCamera() {
        let permissions = info.keys.filter { $0.hasSuffix("UsageDescription") }

        #expect(permissions == ["NSCameraUsageDescription"])
        #expect((info["NSCameraUsageDescription"] as? String)?.isEmpty == false)
    }

    @Test func nothingRelaxesOrUsesTheNetwork() {
        for key in [
            "NSAppTransportSecurity", "UIBackgroundModes", "CFBundleURLTypes", "NSBonjourServices",
            "NSUserActivityTypes", "UIFileSharingEnabled", "NSUbiquitousContainers",
            "BGTaskSchedulerPermittedIdentifiers", "LSApplicationQueriesSchemes",
        ] {
            #expect(info[key] == nil, "\(key)")
        }
    }

    @Test func identityIsTheOneOfTheContract() {
        #expect(Bundle.main.bundleIdentifier == "org.sealedlines.verify")
        #expect(info["UIDeviceFamily"] as? [Int] == [1, 2])
        #expect(info["MinimumOSVersion"] as? String == "17.0")
    }

    @Test func exchangeFilesAreOpenedInPlaceWithTheirOwnType() throws {
        let exported = try #require((info["UTExportedTypeDeclarations"] as? [[String: Any]])?.first)
        #expect(exported["UTTypeIdentifier"] as? String == "org.sealedlines.slines")
        #expect(exported["UTTypeConformsTo"] as? [String] == ["public.data"])
        let tags = exported["UTTypeTagSpecification"] as? [String: [String]]
        #expect(tags == ["public.filename-extension": ["slines"]])

        let documents = try #require(info["CFBundleDocumentTypes"] as? [[String: Any]])
        #expect(documents.count == 1)
        #expect(documents.first?["LSItemContentTypes"] as? [String] == ["org.sealedlines.slines"])
        #expect(documents.first?["CFBundleTypeRole"] as? String == "Viewer")
        #expect(info["LSSupportsOpeningDocumentsInPlace"] as? Bool == true)
    }

    /// Una sola ventana, y la atiende `SceneDelegate`. Que nada se guarda para
    /// restaurarla lo prueban `nothingIsSavedForRestoration` y
    /// `nothingIsGivenToTheSystemToRestoreTheScreen`.
    @Test func applicationHasOneSingleWindowAndTheSceneDelegateAttendsIt() throws {
        let scenes = try #require(info["UIApplicationSceneManifest"] as? [String: Any])

        #expect(scenes["UIApplicationSupportsMultipleScenes"] as? Bool == false)
        let roles = try #require(scenes["UISceneConfigurations"] as? [String: [[String: Any]]])
        #expect(Array(roles.keys) == ["UIWindowSceneSessionRoleApplication"])
        let configurations = try #require(roles["UIWindowSceneSessionRoleApplication"])
        #expect(configurations.count == 1)
        let named = try #require(configurations.first?["UISceneDelegateClassName"] as? String)
        #expect(NSClassFromString(named) == SceneDelegate.self)
        #expect(configurations.first?["UISceneStoryboardFile"] == nil)
    }

    @Test func privacyManifestDeclaresNoTrackingNoDomainsAndNoCollectedData() throws {
        let url = try #require(Bundle.main.url(forResource: "PrivacyInfo", withExtension: "xcprivacy"))
        let manifest = try #require(
            try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil) as? [String: Any])

        #expect(manifest["NSPrivacyTracking"] as? Bool == false)
        #expect((manifest["NSPrivacyTrackingDomains"] as? [Any])?.isEmpty == true)
        #expect((manifest["NSPrivacyCollectedDataTypes"] as? [Any])?.isEmpty == true)
        let accessed = try #require(manifest["NSPrivacyAccessedAPITypes"] as? [[String: Any]])
        #expect(
            Set(accessed.compactMap { $0["NSPrivacyAccessedAPIType"] as? String }) == [
                "NSPrivacyAccessedAPICategoryUserDefaults", "NSPrivacyAccessedAPICategoryFileTimestamp",
            ])
    }
}

/// Los archivos de idioma de la aplicación compilada, que `scripts/ios-strings.mjs`
/// deriva de los de Android: están los siete, cada uno tiene todos los textos y
/// ninguno falla al rellenarse. Sin alguno de ellos, `theSevenLanguagesAreOffered`
/// falla; las pruebas por idioma recorren los siete, estén o no.
@Suite("Archivos de idioma de la aplicación")
struct LocalizationTests {
    private static let catalogs = BundleCatalogs()
    /// Claves que se resuelven por cantidad (plurales), con un número.
    private static let plurals: Set<TextKey> = [.linesSummaryRevealed, .linesSummaryPrivate]

    @Test func theSevenLanguagesAreOffered() {
        #expect(Self.catalogs.languages == Language.allCases)
        #expect(Self.catalogs.folders == ["ca-ES", "ca-ES-valencia", "en", "es", "eu", "gl", "oc"])
    }

    @Test func araneseWritesOneMessageInTheSingular() {
        let texts = Self.catalogs.catalog(.aranese)

        #expect(texts.plural(.linesSummaryRevealed, 1) == "1 messatge ara vista")
        #expect(texts.plural(.linesSummaryRevealed, 2) == "2 messatges ara vista")
    }

    /// El motivo del permiso de cámara es, en cada idioma, «Leer códigos con la
    /// cámara» y la frase que dice que las imágenes no se guardan. Con un
    /// idioma sin su `InfoPlist.strings`, el sistema devolvería el valor por
    /// omisión, que aquí es un centinela.
    @Test(arguments: Language.allCases)
    func cameraPermissionIsExplainedInTheLanguage(language: Language) throws {
        let missing = "\u{1}falta"
        let key = "NSCameraUsageDescription"
        let folder = try #require(Self.catalogs.bundle(of: language), "\(language.rawValue): sin carpeta de idioma")
        let texts = Self.catalogs.catalog(language)
        try #require(texts.language == language)

        let explained = folder.localizedString(forKey: key, value: missing, table: "InfoPlist")

        #expect(explained != missing && explained != key && !explained.isEmpty, "\(language.rawValue)")
        #expect(explained.hasPrefix(texts.text(.scanCodes) + ". "), "\(language.rawValue): «\(explained)»")
        let rest = String(explained.dropFirst(texts.text(.scanCodes).count + 2))
        #expect(!rest.isEmpty && texts.text(.scanHint).hasSuffix(rest), "\(language.rawValue): «\(explained)»")
    }

    @Test func cameraPermissionInSpanishIsTheSentenceOfTheDecision() throws {
        let folder = try #require(Self.catalogs.bundle(of: .spanish))

        #expect(
            folder.localizedString(forKey: "NSCameraUsageDescription", value: "\u{1}", table: "InfoPlist")
                == "Leer códigos con la cámara. Las imágenes se analizan aquí y no se guardan.")
    }

    @Test(arguments: Language.allCases)
    func everyTextExists(language: Language) throws {
        let texts = Self.catalogs.catalog(language)
        try #require(texts.language == language, "\(language.rawValue): sin carpeta de idioma")
        for key in TextKey.allCases where !Self.plurals.contains(key) {
            let text = texts.text(key)
            #expect(text != key.rawValue && !text.isEmpty, "\(language.rawValue): falta \(key.rawValue)")
        }
    }

    @Test(arguments: Language.allCases)
    func holesAreFilledAndPluralsAreWritten(language: Language) throws {
        let texts = Self.catalogs.catalog(language)
        try #require(texts.language == language, "\(language.rawValue): sin carpeta de idioma")
        let filled = [
            texts.text(.scanProgress, "3", "8"), texts.text(.errorCode, "PROTO_FORMAT"),
            texts.text(.lineRevealed, "3", "B"), texts.text(.linePrivate, "3"), texts.marked("U+202E"),
            texts.text(.linesSummary, "uno", "dos"),
            texts.plural(.linesSummaryRevealed, 1), texts.plural(.linesSummaryRevealed, 5),
            texts.plural(.linesSummaryPrivate, 1), texts.plural(.linesSummaryPrivate, 5),
        ]
        for text in filled {
            #expect(!text.contains("%"), "\(language.rawValue): «\(text)»")
            #expect(!text.contains("lines_summary"), "\(language.rawValue): «\(text)»")
        }
        #expect(texts.text(.scanProgress, "3", "8").contains("3"))
        #expect(texts.text(.errorCode, "PROTO_FORMAT").contains("PROTO_FORMAT"))
        #expect(texts.marked("U+202E").contains("U+202E"))
        #expect(texts.plural(.linesSummaryPrivate, 5).contains("5"))
        // Uno y varios se escriben distinto en los siete idiomas, también en aranés,
        // para el que la plataforma no trae reglas de plural.
        for key in [TextKey.linesSummaryRevealed, .linesSummaryPrivate] {
            let one = texts.plural(key, 1)
            #expect(one.contains("1"), "\(language.rawValue): «\(one)»")
            for many in [2, 5] {
                #expect(
                    one != texts.plural(key, many).replacing(String(many), with: "1"), "\(language.rawValue): «\(one)»")
            }
        }
    }
}
