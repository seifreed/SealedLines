import Foundation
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

    func makePreview() -> UIView? {
        nil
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
}

@MainActor
@Suite("Pantalla y cámara")
struct ShellTests {
    let stage = Stage()
    let access = FakeAccess()
    let cameras = Cameras()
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
            main: stage.main.executor,
            settings: settings,
            app: Fixtures.bundle)
        if foreground {
            shell.foreground(true)
        }
        return shell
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

    @Test func whatThePersonDoesReachesTheState() {
        let shell = shell()
        stage.openAndVerify()

        shell.typed("abc")
        shell.compare()
        stage.settle()
        #expect(shell.state.comparison.status == .matched)

        #expect(shell.back())
        #expect(shell.state.screen == .home)
        #expect(!shell.back())
    }

    // MARK: - Idioma

    @Test func languagesOfferedAreTheOnesTheApplicationBrings() {
        #expect(shell().languages == [.spanish, .catalan, .valencian, .aranese])
    }

    @Test func choosingALanguageRewritesTheTextsAndIsRemembered() {
        let shell = shell()
        #expect(shell.language == nil)

        shell.choose(.aranese)

        #expect(shell.catalog.text(.homeTitle) == "Verificar ua entrega")
        #expect(settings.string(forKey: Shell.languageKey) == "oc")
        #expect(self.shell().language == .aranese)
    }

    @Test func goingBackToTheSystemLanguageForgetsTheChoice() {
        let shell = shell()
        shell.choose(.valencian)

        shell.choose(nil)

        #expect(settings.string(forKey: Shell.languageKey) == nil)
        #expect(shell.catalog.bundle == Fixtures.bundle)
    }

    @Test func rememberedLanguageThatIsNoLongerOfferedFollowsTheSystem() {
        settings.set("eu", forKey: Shell.languageKey)
        #expect(shell().language == nil)
        settings.set("otro", forKey: Shell.languageKey)
        #expect(shell().language == nil)
    }

    /// Lo único que la aplicación guarda es la etiqueta del idioma.
    @Test func nothingButTheLanguageIsEverWrittenToTheSettings() {
        let shell = shell()
        stage.openAndVerify()
        shell.typed("referencia dictada")
        shell.compare()
        stage.settle()
        shell.choose(.spanish)
        shell.home()

        #expect(settings.persistentDomain(forName: suite).map { Array($0.keys) } == [Shell.languageKey])
    }
}
