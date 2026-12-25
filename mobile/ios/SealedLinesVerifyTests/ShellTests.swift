import Foundation
import Observation
import Testing
import UIKit

@testable import SealedLinesVerify

/// Permiso de pega: contesta cuando la prueba lo dice.
@MainActor
final class FakeAccess: CameraAccess {
    var permission = CameraPermission.undetermined
    var pending: [@MainActor (Bool) -> Void] = []

    func status() -> CameraPermission {
        permission
    }

    func request(_ answer: @escaping @MainActor (Bool) -> Void) {
        pending.append(answer)
    }

    func answer(_ granted: Bool) {
        permission = granted ? .granted : .denied
        pending.removeFirst()(granted)
    }
}

/// Cámara de pega: anota si está encendida y deja entregar imágenes y fallos.
@MainActor
final class FakeCamera: Camera {
    let pixelLimit: Int
    let listener: CameraListener
    var started = 0
    var stopped = 0

    init(pixelLimit: Int, listener: CameraListener) {
        self.pixelLimit = pixelLimit
        self.listener = listener
    }

    func start() {
        started += 1
    }

    func stop() {
        stopped += 1
    }

    var on: Bool {
        started == 1 && stopped == 0
    }
}

@MainActor
@Suite("Permiso de cámara")
struct ScanRequestTests {
    let stage = Stage()
    let access = FakeAccess()

    private func request() -> ScanRequest {
        ScanRequest(access: access, presenter: stage.presenter)
    }

    @Test func grantedPermissionStartsTheReading() {
        access.permission = .granted

        request().start()

        #expect(stage.state.screen == .scan)
        #expect(access.pending.isEmpty)
    }

    @Test func deniedPermissionIsExplainedWithoutAsking() {
        access.permission = .denied

        request().start()

        #expect(stage.state.notice == .cameraDenied)
        #expect(access.pending.isEmpty)
    }

    @Test func firstTimeThePersonIsAskedAndGrantingStartsTheReading() {
        request().start()
        #expect(stage.state.screen == .home)
        #expect(access.pending.count == 1)

        access.answer(true)

        #expect(stage.state.screen == .scan)
    }

    @Test func refusingIsExplainedAtHome() {
        request().start()

        access.answer(false)

        #expect(stage.state.screen == .home)
        #expect(stage.state.notice == .cameraDenied)
    }

    @Test func askingTwiceShowsOneQuestion() {
        let request = request()

        request.start()
        request.start()

        #expect(access.pending.count == 1)
    }

    /// Hallazgo 3 de la sexta auditoría de Android: llega un «Abrir con» con la
    /// pregunta delante.
    @Test func answerThatArrivesAfterAFileWasOpenedChangesNothing() {
        request().start()
        stage.presenter.open(FakeSource())

        access.answer(false)
        #expect(stage.state.notice == .working)
        stage.settle()

        #expect(stage.state.screen == .result)
        #expect(stage.state.report?.status == .verified)
        #expect(stage.engine.holdsReceipt)
    }

    @Test func grantThatArrivesWithAVerdictOnScreenDoesNotReplaceIt() {
        request().start()
        stage.openAndVerify()

        access.answer(true)

        #expect(stage.state.screen == .result)
    }

    @Test func afterAnInterruptedQuestionThePersonCanAskAgain() {
        let request = request()
        request.start()
        stage.openAndVerify()
        access.answer(true)

        request.start()

        #expect(stage.state.screen == .scan)
    }

    /// Contestada una pregunta, se puede volver a preguntar: si el sistema
    /// sigue sin tener respuesta, la persona no se queda sin poder leer.
    @Test func onceAnsweredTheQuestionCanBeAskedAgain() {
        let request = request()
        request.start()
        stage.openAndVerify()
        // La respuesta llega atrasada y el sistema sigue diciendo que no la hay.
        access.pending.removeFirst()(false)
        #expect(access.pending.isEmpty)

        request.start()

        #expect(access.pending.count == 1)
    }
}

@MainActor
@Suite("Pantalla y cámara")
struct ShellTests {
    let stage = Stage()
    let access = FakeAccess()
    let cameras = Cameras()
    let documents = FakeDocuments()
    let clipboard = FakeClipboard()
    let settings: UserDefaults
    let suite = "pruebas-\(UUID().uuidString)"

    @MainActor
    final class Cameras {
        var made: [FakeCamera] = []
    }

    init() throws {
        settings = try #require(UserDefaults(suiteName: suite))
        settings.removePersistentDomain(forName: suite)
        access.permission = .granted
    }

    private func shell(foreground: Bool = true) -> Shell {
        let shell = Shell(
            presenter: stage.presenter,
            access: access,
            cameras: { [cameras] limit, listener in
                let camera = FakeCamera(pixelLimit: limit, listener: listener)
                cameras.made.append(camera)
                return camera
            },
            documents: documents,
            catalogs: BundleCatalogs(app: Fixtures.bundle),
            memory: StoredLanguage(defaults: settings),
            clipboard: clipboard,
            main: stage.main.executor)
        if foreground {
            shell.foreground(true)
        }
        return shell
    }

    /// Lo que se observa de la pantalla, contado.
    @MainActor
    final class Changes {
        var count = 0
    }

    /// Pintar otra vez el mismo estado no cambia nada de lo que se observa:
    /// ninguna vista se vuelve a pintar ni repite un anuncio.
    @Test func sameStateRenderedAgainChangesNothingThatIsObserved() {
        let shell = shell()
        let changes = Changes()
        let same = shell.state
        let observe = {
            withObservationTracking {
                _ = shell.state
            } onChange: {
                MainActor.assumeIsolated { changes.count += 1 }
            }
        }
        observe()

        shell.render(same)
        #expect(changes.count == 0)

        // El control: con otro estado sí cambia.
        shell.render(.home(same.ticket, .cameraDenied))
        #expect(changes.count == 1)
    }

    @Test func cameraIsOnOnlyDuringTheReading() throws {
        let shell = shell()
        #expect(cameras.made.isEmpty)

        shell.scan()
        let camera = try #require(cameras.made.first)
        #expect(camera.on)
        #expect(camera.pixelLimit == FakeEngine.pixelLimit)
        #expect(shell.camera === camera)

        shell.home()
        #expect(camera.stopped == 1)
        #expect(shell.camera == nil)
    }

    @Test func framesOfTheCameraReachTheCoreAndItsVerdictReleasesTheCamera() throws {
        let shell = shell()
        shell.scan()
        stage.settle()
        let camera = try #require(cameras.made.first)

        camera.listener.frame(1, 1, Data([0]))
        stage.settle()
        #expect(shell.state.progress.status == .partial)
        #expect(camera.on)

        stage.engine.frame = Fixtures.contract("scan-complete.json")
        camera.listener.frame(1, 1, Data([0]))
        stage.settle()

        #expect(shell.state.screen == .result)
        #expect(camera.stopped == 1)
    }

    @Test func cameraThatCannotBeUsedReturnsHomeWithItsNotice() throws {
        let shell = shell()
        shell.scan()
        let camera = try #require(cameras.made.first)

        camera.listener.unavailable()
        stage.settle()

        #expect(shell.state.screen == .home)
        #expect(shell.state.notice == .cameraUnavailable)
        #expect(camera.stopped == 1)
    }

    @Test func failureOfACameraAlreadyReleasedDoesNotDisturbTheNextReading() throws {
        let shell = shell()
        shell.scan()
        let first = try #require(cameras.made.first)
        shell.home()
        shell.scan()

        first.listener.unavailable()
        first.listener.frame(1, 1, Data([0]))
        stage.settle()

        #expect(shell.state.screen == .scan)
        #expect(!stage.engine.calls.contains("scanFrame"))
        #expect(cameras.made.count == 2 && cameras.made[1].on)
    }

    @Test func leavingTheForegroundEndsTheReadingAndReleasesTheCamera() throws {
        let shell = shell()
        shell.scan()
        let camera = try #require(cameras.made.first)

        shell.foreground(false)

        #expect(camera.stopped == 1)
        #expect(shell.state.screen == .home)
        shell.foreground(true)
        #expect(cameras.made.count == 1)
    }

    @Test func leavingTheForegroundKeepsTheVerdictAndTheWrittenReference() {
        let shell = shell()
        stage.openAndVerify()
        shell.typed("abc")

        shell.foreground(false)
        shell.foreground(true)

        #expect(shell.state.verified)
        #expect(shell.state.reference == "abc")
    }

    @Test func noCameraBeforeTheApplicationIsInFront() {
        let shell = shell(foreground: false)

        shell.scan()
        #expect(cameras.made.isEmpty)

        shell.foreground(true)
        #expect(cameras.made.count == 1)
    }

    @Test func closingTheScreenForgetsEverything() throws {
        let shell = shell()
        stage.openAndVerify()

        shell.close()
        stage.settle()

        #expect(stage.state.screen == .home)
        #expect(!stage.engine.holdsReceipt)
    }

    @Test func closingDuringAReadingReleasesTheCamera() throws {
        let shell = shell()
        shell.scan()
        let camera = try #require(cameras.made.first)

        shell.close()

        #expect(camera.stopped == 1)
    }

    /// Undécima auditoría, menor 2: otra pantalla sobre la misma sesión del
    /// núcleo pide algo después. La que se cierra ya no tiene la petición
    /// vigente y su estado sigue en la lectura, pero su cámara se suelta, y sin
    /// tocar el núcleo, que es de la otra.
    @Test func closingAScreenAlreadyReplacedStillReleasesItsCamera() throws {
        let shell = shell()
        shell.scan()
        let camera = try #require(cameras.made.first)
        let successor = stage.newPresenter()
        successor.open(FakeSource())
        stage.settle()
        #expect(camera.on && shell.state.screen == .scan)

        shell.close()
        stage.settle()

        #expect(camera.stopped == 1)
        #expect(shell.camera == nil)
        #expect(successor.state.verified && stage.engine.holdsReceipt)
    }

    @Test func whatThePersonDoesReachesTheState() {
        let shell = shell()
        stage.openAndVerify()

        shell.typed("abc")
        shell.compare()
        stage.settle()
        #expect(shell.state.comparison.status == .matched)

        shell.back()
        #expect(shell.state.screen == .home)
    }

    // MARK: - Documentos

    private let delivery = URL(fileURLWithPath: "/entregas/una.slines")
    private let another = URL(fileURLWithPath: "/entregas/otra.slines")

    @Test func chosenFileIsReadFromItsOwnAddressAndChecked() {
        let shell = shell()

        shell.chosen(.success(delivery))
        #expect(documents.opened == [delivery])
        #expect(shell.state.notice == .working)
        stage.settle()

        #expect(shell.state.verified)
        #expect(stage.engine.calls.contains("openFile"))
    }

    @Test func chosenFileThatCannotBeReadIsSaidAtHome() {
        let shell = shell()
        documents.bytes = nil

        shell.chosen(.success(delivery))
        stage.settle()

        #expect(shell.state.screen == .home && shell.state.notice == .fileUnreadable)
        #expect(!stage.engine.calls.contains("openFile"))
    }

    /// El selector de documentos falla sin entregar nada: se dice, y lo que
    /// hubiera a la vista ya no está vigente.
    @Test func fileThePickerCouldNotDeliverIsSaidAtHome() {
        let shell = shell()
        stage.openAndVerify()

        shell.chosen(.failure(CocoaError(.fileReadNoPermission)))
        stage.settle()

        #expect(shell.state.screen == .home && shell.state.notice == .fileUnreadable)
        #expect(documents.opened.isEmpty)
        #expect(!stage.engine.holdsReceipt)
    }

    @Test func oneDeliveredDocumentIsOpened() {
        let shell = shell()

        shell.deliver([delivery])
        stage.settle()

        #expect(documents.opened == [delivery])
        #expect(documents.discarded.isEmpty)
        #expect(shell.state.verified)
    }

    /// Con varios a la vez no se sabría de cuál es el veredicto: no se
    /// comprueba ninguno, no queda ninguna copia y se dice.
    @Test func severalDeliveredDocumentsAreNotCheckedAndNoCopyIsKept() {
        let shell = shell()
        stage.openAndVerify()

        shell.deliver([delivery, another])
        stage.settle()

        #expect(documents.opened.isEmpty)
        #expect(documents.discarded == [[delivery, another]])
        #expect(shell.state.screen == .home && shell.state.notice == .fileUnreadable)
        #expect(!stage.engine.holdsReceipt)
    }

    @Test func nothingDeliveredChangesNothing() {
        let shell = shell()
        stage.openAndVerify()

        shell.deliver([])

        #expect(shell.state.verified)
        #expect(documents.log.isEmpty)
    }

    /// Las copias de un uso anterior se borran antes de abrir nada, y la que
    /// se acaba de entregar no.
    @Test func launchingSweepsOldCopiesBeforeOpeningWhatWasDelivered() {
        let shell = shell()

        shell.launch(delivered: [delivery])

        #expect(documents.swept == [[delivery]])
        #expect(documents.log == ["sweep", "source"])
    }

    @Test func launchingWithNothingDeliveredStillSweepsOldCopies() {
        let shell = shell()

        shell.launch(delivered: [])

        #expect(documents.swept == [[]])
        #expect(documents.opened.isEmpty)
        #expect(shell.state.screen == .home && shell.state.notice == .none)
    }

    // MARK: - Idioma

    @Test func languagesOfferedAreTheOnesTheApplicationBrings() {
        #expect(shell().languages == [.spanish, .catalan, .valencian, .aranese])
    }

    @Test func choosingALanguageRewritesTheTextsAndIsRemembered() {
        let shell = shell()
        #expect(shell.language == nil)

        shell.choose(.aranese)

        #expect(shell.language == .aranese)
        #expect(shell.catalog.text(.homeTitle) == "Verificar ua entrega")
        #expect(settings.string(forKey: StoredLanguage.key) == "oc")
        #expect(self.shell().language == .aranese)
    }

    @Test func goingBackToTheSystemLanguageForgetsTheChoice() {
        let shell = shell()
        shell.choose(.valencian)

        shell.choose(nil)

        #expect(settings.string(forKey: StoredLanguage.key) == nil)
        #expect(shell.catalog.language == nil)
        #expect(shell.catalog.text(.homeTitle) == "Comprobar una entrega")
    }

    @Test func rememberedLanguageThatIsNoLongerOfferedFollowsTheSystem() {
        settings.set("eu", forKey: StoredLanguage.key)
        #expect(shell().language == nil)
        settings.set("otro", forKey: StoredLanguage.key)
        #expect(shell().language == nil)
    }

    /// Lo único que la aplicación guarda es la etiqueta del idioma: ni en los
    /// ajustes que se le dan ni, por su cuenta, en los de la aplicación.
    @Test func nothingButTheLanguageIsEverWrittenToTheSettings() throws {
        let application = try #require(Bundle.main.bundleIdentifier)
        let before = UserDefaults.standard.persistentDomain(forName: application) as NSDictionary?
        let shell = shell()
        stage.openAndVerify()
        shell.typed("referencia dictada")
        shell.compare()
        stage.settle()
        shell.copy("texto copiado")
        shell.choose(.spanish)
        shell.scan()
        shell.home()
        shell.close()
        stage.settle()

        #expect(settings.persistentDomain(forName: suite) as NSDictionary? == [StoredLanguage.key: "es"])
        #expect(UserDefaults.standard.persistentDomain(forName: application) as NSDictionary? == before)
    }

    /// Lo copiado va a donde la raíz de composición diga, tal cual.
    @Test func whatThePersonCopiesGoesToTheClipboardItWasGiven() {
        let shell = shell()

        shell.copy("abc[U+202E]dcba")

        #expect(clipboard.copied == ["abc[U+202E]dcba"])
    }
}
