import Foundation
import Testing

@testable import SealedLinesVerify

/// La puerta detrás de una referencia, para preguntarle dentro de una comprobación.
final class Gate {
    private var gate = CameraGate()

    func acquire(_ state: ViewState, foreground: Bool) -> Bool {
        gate.acquire(state, foreground: foreground)
    }

    func release(_ state: ViewState, foreground: Bool) -> Bool {
        gate.release(state, foreground: foreground)
    }
}

@Suite("Cuándo se enciende la cámara")
struct CameraGateTests {
    private let home = ViewState.home(1, .none)
    private let scan = ViewState.scan(2)

    @Test func cameraIsOnOnlyWhileReadingInTheForeground() {
        let gate = Gate()

        #expect(!gate.acquire(home, foreground: true))
        #expect(!gate.acquire(scan, foreground: false))
        #expect(gate.acquire(scan, foreground: true))
        #expect(!gate.acquire(scan, foreground: true))
        #expect(!gate.release(scan, foreground: true))
    }

    @Test func progressOfTheSameReadingKeepsTheCamera() {
        let gate = Gate()
        _ = gate.acquire(scan, foreground: true)

        #expect(!gate.release(scan.scanning(.complete(.rejected("X"))), foreground: true))
    }

    @Test func leavingTheReadingReleasesItOnce() {
        let gate = Gate()
        _ = gate.acquire(scan, foreground: true)

        #expect(gate.release(home, foreground: true))
        #expect(!gate.release(home, foreground: true))
    }

    @Test func leavingTheForegroundReleasesItAndComingBackTakesItAgain() {
        let gate = Gate()
        _ = gate.acquire(scan, foreground: true)

        #expect(gate.release(scan, foreground: false))
        #expect(gate.acquire(scan, foreground: true))
    }

    @Test func anotherReadingHasItsOwnCamera() {
        let gate = Gate()
        _ = gate.acquire(scan, foreground: true)
        let other = ViewState.scan(3)

        #expect(gate.release(other, foreground: true))
        #expect(gate.acquire(other, foreground: true))
    }

    @Test func verdictReleasesTheCamera() {
        let gate = Gate()
        _ = gate.acquire(scan, foreground: true)

        #expect(gate.release(scan.result(.rejected("X")), foreground: true))
    }
}

@Suite("Tamaño de imagen de la cámara")
struct CaptureSizeTests {
    /// Los tamaños son los de los ajustes de la cámara que llevan su nombre.
    @Test func sizesAreTheOnesOfTheirCameraPresets() {
        #expect(CaptureSize.allCases.map(\.width) == [1920, 1280, 640, 352])
        #expect(CaptureSize.allCases.map(\.height) == [1080, 720, 480, 288])
        #expect(CaptureSize.allCases.map(\.pixels) == [2_073_600, 921_600, 307_200, 101_376])
    }

    @Test func imageOfOnePixelFitsAndOneWithoutASideDoesNot() {
        #expect(CaptureSize.fits(width: 1, height: 1, pixelLimit: 1))
        #expect(!CaptureSize.fits(width: 0, height: 1, pixelLimit: 1))
        #expect(!CaptureSize.fits(width: 1, height: 0, pixelLimit: 1))
    }

    @Test func theLargestSizeTheCoreAdmitsIsChosen() {
        #expect(CaptureSize.pick(pixelLimit: 1_000_000) { _ in true } == .hd1280x720)
        #expect(CaptureSize.pick(pixelLimit: 1920 * 1080) { _ in true } == .hd1920x1080)
        #expect(CaptureSize.pick(pixelLimit: 640 * 480) { _ in true } == .vga640x480)
    }

    @Test func sizesTheCameraDoesNotOfferAreSkipped() {
        #expect(CaptureSize.pick(pixelLimit: 1_000_000) { $0 != .hd1280x720 } == .vga640x480)
    }

    @Test func noSizeMeansNoCamera() {
        #expect(CaptureSize.pick(pixelLimit: 1_000_000) { _ in false } == nil)
        #expect(CaptureSize.pick(pixelLimit: 100) { _ in true } == nil)
        #expect(CaptureSize.pick(pixelLimit: 0) { _ in true } == nil)
    }

    @Test func imageFitsOnlyWithinTheLimit() {
        #expect(CaptureSize.fits(width: 1280, height: 720, pixelLimit: 1_000_000))
        #expect(CaptureSize.fits(width: 1000, height: 1000, pixelLimit: 1_000_000))
        #expect(!CaptureSize.fits(width: 1001, height: 1000, pixelLimit: 1_000_000))
        #expect(!CaptureSize.fits(width: 1920, height: 1080, pixelLimit: 1_000_000))
        #expect(!CaptureSize.fits(width: 0, height: 720, pixelLimit: 1_000_000))
        #expect(!CaptureSize.fits(width: 1280, height: 0, pixelLimit: 1_000_000))
        #expect(!CaptureSize.fits(width: -1, height: -1, pixelLimit: 1_000_000))
        #expect(!CaptureSize.fits(width: .max, height: .max, pixelLimit: 1_000_000))
    }
}

@Suite("Huecos de los textos")
struct FormatTests {
    @Test func androidAndPlatformHolesAreFilled() {
        #expect(Format.fill("Posición %1$d · %2$s", ["3", "B"]) == "Posición 3 · B")
        #expect(Format.fill("Código: %1$@", ["X"]) == "Código: X")
        #expect(Format.fill("%@ y %@.", ["uno", "dos"]) == "uno y dos.")
        #expect(Format.fill("%lld de %ld", ["1", "8"]) == "1 de 8")
        #expect(Format.fill("%2$s antes que %1$s", ["a", "b"]) == "b antes que a")
        // Un hueco con posición no gasta el turno de los que no la llevan.
        #expect(Format.fill("%2$s y %s", ["a", "b"]) == "b y a")
    }

    @Test func percentIsWrittenAsIs() {
        #expect(Format.fill("100 %% de %1$s", ["x"]) == "100 % de x")
        #expect(Format.fill("un 5 % más", []) == "un 5 % más")
        #expect(Format.fill("acaba en %", []) == "acaba en %")
    }

    @Test func holeThatCannotBeFilledIsLeftWrittenAndNothingFails() {
        #expect(Format.fill("%3$s", ["a"]) == "%3$s")
        // Un número sin `$` no es una posición: el hueco no se entiende.
        #expect(Format.fill("%1ds", ["a"]) == "%1ds")
        #expect(Format.fill("%s y %s", ["a"]) == "a y %s")
        #expect(Format.fill("%0$s", ["a"]) == "%0$s")
        #expect(Format.fill("%q", ["a"]) == "%q")
        #expect(Format.fill("%.2f", ["a"]) == "%.2f")
        #expect(Format.fill("", ["a"]) == "")
    }

    @Test func valueWithAHoleInsideIsNotFilledAgain() {
        #expect(Format.fill("%1$s %2$s", ["%2$s", "b"]) == "%2$s b")
    }
}

@Suite("Idiomas")
struct LanguagesTests {
    @Test func tagsAndFoldersAreRecognised() {
        #expect(Language.of(tag: "es") == .spanish)
        #expect(Language.of(tag: "es-ES") == .spanish)
        #expect(Language.of(tag: "en_GB") == .english)
        #expect(Language.of(tag: "ca") == .catalan)
        #expect(Language.of(tag: "ca-ES") == .catalan)
        #expect(Language.of(tag: "ca-ES-valencia") == .valencian)
        #expect(Language.of(tag: "ca-valencia") == .valencian)
        #expect(Language.of(tag: "CA_ES_VALENCIA") == .valencian)
        #expect(Language.of(tag: "eu") == .basque)
        #expect(Language.of(tag: "gl-ES") == .galician)
        #expect(Language.of(tag: "oc") == .aranese)
        #expect(Language.of(tag: "oc-ES-aranes") == .aranese)
        #expect(Language.of(tag: "fr") == nil)
        #expect(Language.of(tag: "Base") == nil)
        #expect(Language.of(tag: "") == nil)
    }

    @Test func eachLanguageFindsItsOwnFolder() {
        let folders = ["Base", "en", "es", "ca-ES", "ca-ES-valencia", "eu", "gl", "oc"]

        #expect(Language.offered(among: folders) == Language.allCases)
        #expect(Language.catalan.folder(among: folders) == "ca-ES")
        #expect(Language.catalan.folder(among: ["ca-ES", "ca", "ca-ES-valencia"]) == "ca")
        #expect(Language.valencian.folder(among: folders) == "ca-ES-valencia")
        #expect(Language.aranese.folder(among: folders) == "oc")
    }

    @Test func catalanNeverTakesTheValencianFolderNorTheOtherWayRound() {
        #expect(Language.catalan.folder(among: ["ca-ES-valencia"]) == nil)
        #expect(Language.valencian.folder(among: ["ca", "ca-ES"]) == nil)
        #expect(Language.valencian.folder(among: ["ca", "ca-valencia"]) == "ca-valencia")
        #expect(Language.aranese.folder(among: ["oc-ES"]) == "oc-ES")
    }

    @Test func onlyLanguagesWithAFolderAreOffered() {
        #expect(Language.offered(among: []) == [])
        #expect(Language.offered(among: ["en", "fr", "eu"]) == [.english, .basque])
    }

    @Test func araneseCountsLikeSpanishAndTheRestLikeThemselves() {
        #expect(Language.aranese.pluralRules == "es")
        #expect(Language.allCases.filter { $0 != .aranese }.allSatisfy { $0.pluralRules == $0.rawValue })
    }

    @Test func eachLanguageIsNamedInItself() {
        #expect(
            Language.allCases.map(\.ownName) == [
                "Castellano", "English", "Català", "Valencià", "Euskara", "Galego", "Aranés",
            ])
    }
}

/// Con el catálogo de prueba del objetivo de pruebas, no con el de la aplicación.
@Suite("Textos en un idioma")
struct CatalogTests {
    private let catalogs = BundleCatalogs(app: Fixtures.bundle)

    @Test func textsComeFromTheFolderOfTheChosenLanguage() {
        #expect(catalogs.catalog(.spanish).text(.homeTitle) == "Comprobar una entrega")
        #expect(catalogs.catalog(.aranese).text(.homeTitle) == "Verificar ua entrega")
        #expect(catalogs.catalog(.catalan).text(.homeTitle) == "Comprovar un lliurament")
        #expect(catalogs.catalog(.valencian).text(.homeTitle) == "Comprovar una entrega")
    }

    @Test func onlyFoldersThatExistWithTheirTextsCount() {
        #expect(catalogs.folders == ["ca", "ca-ES-valencia", "es", "oc"])
        #expect(catalogs.languages == [.spanish, .catalan, .valencian, .aranese])
    }

    @Test func languageWithoutAFolderFollowsTheSystem() {
        #expect(catalogs.catalog(.basque).language == nil)
        #expect(catalogs.catalog(nil).language == nil)
        #expect(catalogs.catalog(.aranese).language == .aranese)
        #expect(catalogs.bundle(of: .basque) == nil)
    }

    @Test func holesAreFilledWhateverTheirStyle() {
        let texts = catalogs.catalog(.spanish)

        #expect(texts.text(.scanProgress, "3", "8") == "Tramas recibidas: 3 de 8")
        #expect(texts.text(.errorCode, "PROTO_FORMAT") == "Código: PROTO_FORMAT")
        #expect(texts.marked("U+202E") == "carácter invisible U+202E")
    }

    /// Un plural escrito sin reglas de la plataforma se rellena como cualquier
    /// otro texto: un hueco para el que no hay valor se queda escrito.
    @Test func pluralWithoutRulesOfThePlatformIsFilledLikeAnyOtherText() {
        let texts = catalog([.linesSummaryRevealed: "%1$d de %2$d a la vista"])

        #expect(texts.plural(.linesSummaryRevealed, 3) == "3 de %2$d a la vista")
    }

    @Test func pluralsFollowTheRulesOfTheLanguage() {
        let texts = catalogs.catalog(.spanish)

        #expect(texts.plural(.linesSummaryRevealed, 1) == "1 mensaje a la vista")
        #expect(texts.plural(.linesSummaryRevealed, 2) == "2 mensajes a la vista")
        #expect(texts.plural(.linesSummaryRevealed, 0) == "0 mensajes a la vista")
    }

    @Test func missingTextIsItsKeyAndNeverFails() {
        let texts = catalogs.catalog(.aranese)

        #expect(texts.text(.again) == "again")
        #expect(texts.text(.errorCode, "X") == "error_code")
        #expect(texts.plural(.linesSummaryPrivate, 3) == "lines_summary_private")
    }
}
