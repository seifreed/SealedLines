import Foundation
import SwiftUI
import Testing
import UIKit

@testable import SealedLinesVerify

/// Una pantalla con su estado, su cámara y sus documentos de pega, montada en
/// ventanas de verdad sobre la escena de la aplicación que aloja las pruebas.
@MainActor
final class Mounted {
    let stage = Stage()
    let access = FakeAccess()
    let documents = FakeDocuments()
    var cameras: [FakeCamera] = []
    private(set) lazy var shell = Shell(
        presenter: stage.presenter,
        access: access,
        cameras: { [unowned self] limit, listener in
            let camera = FakeCamera(pixelLimit: limit, listener: listener)
            cameras.append(camera)
            return camera
        },
        documents: documents,
        catalogs: BundleCatalogs(app: Fixtures.bundle),
        memory: StoredLanguage(defaults: UserDefaults(suiteName: "pruebas-\(UUID().uuidString)") ?? .standard),
        main: stage.main.executor)

    init() {
        access.permission = .granted
    }

    static func scene() throws -> UIWindowScene {
        try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
    }

    /// Un delegado de escena con esta pantalla, todavía sin conectar.
    func delegate() -> SceneDelegate {
        let delegate = SceneDelegate()
        delegate.makeShell = { [self] in shell }
        delegate.previews = { _ in nil }
        return delegate
    }

    static func find<Wanted: UIView>(_ kind: Wanted.Type, in view: UIView?) -> [Wanted] {
        guard let view else {
            return []
        }
        return ((view as? Wanted).map { [$0] } ?? []) + view.subviews.flatMap { find(kind, in: $0) }
    }

    /// Deja que SwiftUI pinte hasta que se cumpla lo esperado.
    static func painted(_ window: UIWindow?, until done: () -> Bool) async throws {
        for _ in 0..<200 where !done() {
            window?.rootViewController?.view.setNeedsLayout()
            window?.rootViewController?.view.layoutIfNeeded()
            try await Task.sleep(for: .milliseconds(10))
        }
        try #require(done(), "La pantalla no llegó a pintarse")
    }
}

/// Todo lo que monta ventanas o cambia algo de la aplicación entera (la voz
/// del lector de pantalla), de una en una: la aplicación que aloja las pruebas
/// es una sola.
@MainActor
@Suite("En la aplicación montada", .serialized)
struct MountedTests {
    /// `SceneDelegate` de verdad, con ventanas de verdad, en el simulador: la tapa
    /// de privacidad es una invariante del producto (decisión 0040, punto 3).
    @MainActor
    @Suite("Ventana y tapa de privacidad")
    struct SceneTests {
        private let mounted = Mounted()
        private let delivery = URL(fileURLWithPath: "/entregas/una.slines")

        private func connected(delivered: [URL] = []) throws -> (SceneDelegate, UIWindowScene) {
            let scene = try Mounted.scene()
            let delegate = mounted.delegate()
            delegate.connect(scene, delivered: delivered)
            return (delegate, scene)
        }

        @Test func contentIsCoveredUntilTheApplicationIsInFront() throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            let cover = try #require(delegate.cover)
            let window = try #require(delegate.window)

            #expect(!cover.isHidden)
            #expect(cover.windowScene === scene && window.windowScene === scene)
            #expect(cover.windowLevel > window.windowLevel && cover.windowLevel > .alert)
            #expect(!cover.isUserInteractionEnabled && cover.accessibilityElementsHidden)

            delegate.sceneDidBecomeActive(scene)
            #expect(cover.isHidden)
            #expect(!window.isHidden)
        }

        /// El selector de aplicaciones fotografía la ventana al dejar de estar
        /// activa: la tapa ya está puesta.
        @Test func leavingTheFrontCoversTheContentAndComingBackUncoversIt() throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            let cover = try #require(delegate.cover)
            delegate.sceneDidBecomeActive(scene)

            delegate.sceneWillResignActive(scene)
            #expect(!cover.isHidden)
            delegate.sceneDidEnterBackground(scene)
            #expect(!cover.isHidden)
            delegate.sceneWillEnterForeground(scene)
            #expect(!cover.isHidden)

            delegate.sceneDidBecomeActive(scene)
            #expect(cover.isHidden)
        }

        @Test func coverShowsNothingOfTheVerdict() async throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            mounted.stage.openAndVerify()
            delegate.sceneWillResignActive(scene)
            let cover = try #require(delegate.cover)

            cover.rootViewController?.view.layoutIfNeeded()

            #expect(Mounted.find(UITextField.self, in: cover).isEmpty)
            #expect(Mounted.find(SensitiveTextView.self, in: cover).isEmpty)
        }

        @Test func recordingOrMirroringTheScreenCoversTheContentWhileItLasts() async throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            let cover = try #require(delegate.cover)
            let window = try #require(delegate.window)
            delegate.sceneDidBecomeActive(scene)
            #expect(cover.isHidden)

            window.traitOverrides.sceneCaptureState = .active
            try await Mounted.painted(window) { !cover.isHidden }

            window.traitOverrides.sceneCaptureState = .inactive
            try await Mounted.painted(window) { cover.isHidden }
        }

        @Test func goingToTheBackgroundEndsTheReadingAndReleasesTheCamera() throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            delegate.sceneWillEnterForeground(scene)
            mounted.shell.scan()
            let camera = try #require(mounted.cameras.first)
            #expect(camera.on)

            delegate.sceneDidEnterBackground(scene)

            #expect(camera.stopped == 1)
            #expect(mounted.shell.state.screen == .home)
        }

        @Test func noCameraUntilTheSceneIsInTheForeground() throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }

            mounted.shell.scan()
            #expect(mounted.cameras.isEmpty)

            delegate.sceneWillEnterForeground(scene)
            #expect(mounted.cameras.count == 1)
        }

        /// El paso siguiente es cotejar la referencia, que a menudo llega por otra
        /// aplicación del mismo teléfono.
        @Test func goingToTheBackgroundKeepsTheVerdictAndTheWrittenReference() throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            delegate.sceneWillEnterForeground(scene)
            mounted.stage.openAndVerify()
            mounted.shell.typed("abc")

            delegate.sceneWillResignActive(scene)
            delegate.sceneDidEnterBackground(scene)
            delegate.sceneWillEnterForeground(scene)
            delegate.sceneDidBecomeActive(scene)

            #expect(mounted.shell.state.verified && mounted.shell.state.reference == "abc")
            #expect(mounted.stage.engine.holdsReceipt)
        }

        @Test func documentDeliveredOnLaunchIsOpenedAfterSweepingOldCopies() throws {
            let (delegate, scene) = try connected(delivered: [delivery])
            defer { delegate.sceneDidDisconnect(scene) }
            mounted.stage.settle()

            #expect(mounted.documents.log == ["sweep", "source"])
            #expect(mounted.documents.swept == [[delivery]] && mounted.documents.opened == [delivery])
            #expect(mounted.shell.state.verified)
        }

        @Test func launchWithNothingDeliveredSweepsOldCopiesAndStaysAtHome() throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }

            #expect(mounted.documents.log == ["sweep"])
            #expect(mounted.shell.state.screen == .home)
        }

        @Test func closingTheSceneForgetsTheVerdictAndTakesItsWindowsAway() throws {
            let (delegate, scene) = try connected()
            mounted.stage.openAndVerify()
            let cover = try #require(delegate.cover)
            let window = try #require(delegate.window)

            delegate.sceneDidDisconnect(scene)
            mounted.stage.settle()

            #expect(delegate.window == nil && delegate.cover == nil)
            #expect(window.isHidden && cover.isHidden)
            #expect(!mounted.stage.engine.holdsReceipt)
            #expect(mounted.stage.state.screen == .home)
        }

        @Test func nothingIsGivenToTheSystemToRestoreTheScreen() throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            mounted.stage.openAndVerify()

            #expect(delegate.stateRestorationActivity(for: scene) == nil)
        }
    }

    /// Las pantallas de SwiftUI montadas de verdad: lo que se puede mirar de ellas
    /// desde fuera son sus piezas de UIKit, el campo de la referencia y el texto
    /// revelado.
    @MainActor
    @Suite("Pantallas montadas")
    struct ScreensTests {
        private let mounted = Mounted()

        private func window() -> UIWindow {
            let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
            window.rootViewController = UIHostingController(
                rootView: RootView(shell: mounted.shell, previews: { _ in nil }))
            window.isHidden = false
            return window
        }

        @Test func checkedDeliveryShowsItsRevealedTextAndTheFieldToCompare() async throws {
            let window = window()
            defer { window.isHidden = true }
            #expect(Mounted.find(UITextField.self, in: window).isEmpty)

            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(SensitiveTextView.self, in: window).isEmpty }

            #expect(
                Mounted.find(SensitiveTextView.self, in: window).map(\.text) == ["Si haces eso, no vuelvas mañana."])
            #expect(Mounted.find(UITextField.self, in: window).count == 1)
        }

        @Test func markedCharacterOfARevealedTextIsPaintedByItsCode() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.stage.engine.file = Fixtures.contract("verified-marked.json")

            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(SensitiveTextView.self, in: window).isEmpty }

            #expect(Mounted.find(SensitiveTextView.self, in: window).map(\.text) == ["abc\u{2066}[U+202E]\u{2069}dcba"])
        }

        @Test func rejectedFileShowsNeitherReceiptNorFieldToCompare() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }

            mounted.stage.engine.file = Fixtures.contract("rejected.json")
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { Mounted.find(UITextField.self, in: window).isEmpty }

            #expect(mounted.shell.state.report?.status == .rejected)
            #expect(Mounted.find(SensitiveTextView.self, in: window).isEmpty)
        }

        /// Al salir del veredicto sus vistas se destruyen, y con ellas el recibo
        /// y la referencia escrita.
        @Test func leavingTheVerdictTakesItsViewsAway() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }

            mounted.shell.home()
            try await Mounted.painted(window) { Mounted.find(UITextField.self, in: window).isEmpty }

            #expect(Mounted.find(SensitiveTextView.self, in: window).isEmpty)
        }

        @Test func whatIsTypedInTheFieldReachesTheStateAndComesBackToIt() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }
            let field = try #require(Mounted.find(UITextField.self, in: window).first)

            field.text = "abc"
            field.sendActions(for: .editingChanged)

            #expect(mounted.shell.state.reference == "abc" && mounted.shell.state.canCompare)
        }

        /// Con un idioma elegido aquí, el lector de pantalla usa su voz.
        @Test func chosenLanguageIsTheOneTheScreenReaderSpeaks() async throws {
            let window = window()
            defer {
                window.isHidden = true
                Voice.speak(in: nil)
            }
            try await Mounted.painted(window) { true }

            mounted.shell.choose(.valencian)
            try await Mounted.painted(window) { UIApplication.shared.accessibilityLanguage == "ca" }

            mounted.shell.choose(nil)
            try await Mounted.painted(window) { UIApplication.shared.accessibilityLanguage == nil }
        }
    }

    @MainActor
    @Suite("Voz del lector de pantalla")
    struct VoiceTests {
        @Test func announcementCarriesTheLanguageOfItsText() {
            let spoken = Voice.announcement("Las referencias coinciden.", in: "eu")

            #expect(spoken.string == "Las referencias coinciden.")
            #expect(spoken.attribute(.accessibilitySpeechLanguage, at: 0, effectiveRange: nil) as? String == "eu")
        }

        @Test func applicationIsSpokenInTheChosenLanguageAndBackInTheSystemOne() {
            defer { Voice.speak(in: nil) }

            Voice.speak(in: "eu")
            #expect(UIApplication.shared.accessibilityLanguage == "eu")

            Voice.speak(in: nil)
            #expect(UIApplication.shared.accessibilityLanguage == nil)
        }

        @Test func announcementInTheSystemLanguageCarriesNoLanguage() {
            let spoken = Voice.announcement("Buscando", in: nil)

            #expect(spoken.attributes(at: 0, effectiveRange: nil).isEmpty)
        }
    }
}
