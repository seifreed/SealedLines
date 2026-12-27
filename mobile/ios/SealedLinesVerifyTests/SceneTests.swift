import Foundation
import SwiftUI
import Testing
import UIKit
import os

@testable import SealedLinesVerify

/// Una pantalla con su estado, su cámara y sus documentos de pega, montada en
/// ventanas de verdad sobre la escena de la aplicación que aloja las pruebas.
@MainActor
final class Mounted {
    let stage = Stage()
    let access = FakeAccess()
    let documents = FakeDocuments()
    let clipboard = FakeClipboard()
    var cameras: [FakeCamera] = []
    private let catalogs: Catalogs
    private(set) lazy var shell = Shell(
        presenter: stage.presenter,
        access: access,
        cameras: { [unowned self] limit, listener in
            let camera = FakeCamera(pixelLimit: limit, listener: listener)
            cameras.append(camera)
            return camera
        },
        documents: documents,
        catalogs: catalogs,
        memory: StoredLanguage(defaults: UserDefaults(suiteName: "pruebas-\(UUID().uuidString)") ?? .standard),
        clipboard: clipboard,
        main: stage.main.executor)

    /// - Parameter catalogs: los textos; por omisión, los del catálogo de prueba
    init(catalogs: Catalogs = BundleCatalogs(app: Fixtures.bundle)) {
        self.catalogs = catalogs
        access.permission = .granted
    }

    static func scene() throws -> UIWindowScene {
        try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
    }

    /// Da a una ventana ya visible el tamaño con el que, dentro de los
    /// márgenes que el sistema le pone, le queda ese sitio para pintar. Los
    /// márgenes son de cada modelo de iPhone, de cómo está girado y del
    /// sistema: una prueba que mide lo pintado fija el sitio, no la ventana.
    static func fit(_ window: UIWindow, space: CGSize) {
        // Los márgenes pueden cambiar con el tamaño: se ajusta hasta que no cambian.
        for _ in 0..<3 {
            window.layoutIfNeeded()
            let margins = window.safeAreaInsets
            window.frame.size = CGSize(
                width: space.width + margins.left + margins.right,
                height: space.height + margins.top + margins.bottom)
        }
        window.layoutIfNeeded()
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

    /// El botón de una acción, por su título.
    static func button(_ title: String, in window: UIWindow?) -> UIButton? {
        find(UIButton.self, in: window).first { $0.configuration?.title == title }
    }

    /// Pulsa un botón: lo que UIKit hace con él tras el toque. Un botón apagado
    /// no se puede pulsar.
    static func press(_ button: UIButton?) throws {
        let button = try #require(button, "El botón no está en la pantalla")
        try #require(button.isEnabled, "El botón está apagado")
        try #require(button.window != nil, "El botón ya no está en la pantalla")
        button.sendActions(for: .primaryActionTriggered)
    }

    /// La vista que recibiría un toque en ese punto de la escena: la de la
    /// ventana visible de más arriba que lo acepte, como hace UIKit.
    static func touched(_ point: CGPoint, in scene: UIWindowScene) -> UIView? {
        let front = scene.windows.enumerated()
            .filter { !$0.element.isHidden }
            .sorted { ($0.element.windowLevel.rawValue, $0.offset) > ($1.element.windowLevel.rawValue, $1.offset) }
        return front.lazy.compactMap { $0.element.hitTest($0.element.convert(point, from: nil), with: nil) }.first
    }

    /// Una vuelta de pintado de SwiftUI.
    private static func round(_ window: UIWindow?) async throws {
        window?.rootViewController?.view.setNeedsLayout()
        window?.rootViewController?.view.layoutIfNeeded()
        try await Task.sleep(for: .milliseconds(10))
    }

    /// Deja que SwiftUI pinte hasta que se cumpla lo esperado.
    /// - Returns: las vueltas que hicieron falta
    @discardableResult
    static func painted(_ window: UIWindow?, rounds limit: Int = 200, until done: () -> Bool) async throws -> Int {
        var rounds = 0
        while rounds < limit, !done() {
            try await round(window)
            rounds += 1
        }
        try #require(done(), "La pantalla no llegó a pintarse")
        return rounds
    }

    /// Desplaza la página hasta que esa pieza quede a la vista.
    static func reveal(_ view: UIView, in window: UIWindow) async throws {
        var parent = view.superview
        while let above = parent, !(above is UIScrollView) {
            parent = above.superview
        }
        let scroll = try #require(parent as? UIScrollView, "La pieza no está en una página")
        scroll.scrollRectToVisible(view.convert(view.bounds, to: scroll), animated: false)
        try await settled(window, rounds: 5)
    }

    /// Deja que SwiftUI pinte un número de vueltas, para afirmar después que
    /// algo no ha aparecido.
    static func settled(_ window: UIWindow?, rounds: Int) async throws {
        for _ in 0..<rounds {
            try await round(window)
        }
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

        /// Con el veredicto pintado en la ventana (el control: con este mismo
        /// método sí se ve), la tapa la cubre entera y no lleva nada de él.
        @Test func coverShowsNothingOfTheVerdict() async throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            delegate.sceneDidBecomeActive(scene)
            mounted.stage.openAndVerify()
            let window = try #require(delegate.window)
            let rounds = try await Mounted.painted(window) {
                !Mounted.find(SensitiveTextView.self, in: window).isEmpty
                    && !Mounted.find(UITextField.self, in: window).isEmpty
            }

            delegate.sceneWillResignActive(scene)
            let cover = try #require(delegate.cover)
            try await Mounted.settled(cover, rounds: rounds + 20)

            #expect(!cover.isHidden)
            #expect(cover.frame == window.frame && cover.rootViewController?.view.frame == cover.bounds)
            #expect(Mounted.find(UITextField.self, in: cover).isEmpty)
            #expect(Mounted.find(SensitiveTextView.self, in: cover).isEmpty)
            #expect(Mounted.find(UITextView.self, in: cover).isEmpty)
        }

        /// Undécima auditoría, menor 3. Durante una grabación la aplicación
        /// sigue activa: un toque sobre un botón tapado se lo queda la tapa. El
        /// control: sin tapa, el mismo toque llega al botón.
        @Test func coverTakesTheTouchesThatWouldReachWhatItCovers() async throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            let cover = try #require(delegate.cover)
            let window = try #require(delegate.window)
            delegate.sceneDidBecomeActive(scene)
            mounted.stage.openAndVerify()
            let again = mounted.shell.catalog.text(.again)
            try await Mounted.painted(window) { Mounted.button(again, in: window).map { $0.bounds.width > 0 } == true }
            let button = try #require(Mounted.button(again, in: window))
            // El botón va al final de la página: en una pantalla baja queda
            // fuera de la vista, donde no hay toque que le llegue.
            try await Mounted.reveal(button, in: window)
            let point = button.convert(CGPoint(x: button.bounds.midX, y: button.bounds.midY), to: nil)
            try #require(scene.coordinateSpace.bounds.contains(point), "\(point)")
            #expect(Mounted.touched(point, in: scene) === button)

            window.traitOverrides.sceneCaptureState = .active
            try await Mounted.painted(window) { !cover.isHidden }

            let taken = try #require(Mounted.touched(point, in: scene))
            #expect(taken === cover || taken.isDescendant(of: cover))
            #expect(mounted.shell.state.verified)

            window.traitOverrides.sceneCaptureState = .inactive
            try await Mounted.painted(window) { cover.isHidden }
            #expect(Mounted.touched(point, in: scene) === button)
        }

        /// Lo tapado tampoco se oye: el lector de pantalla no encuentra nada en
        /// la ventana del contenido mientras la tapa está puesta, y la tapa solo
        /// le dice el nombre de la aplicación.
        @Test func whatIsCoveredIsHiddenFromTheScreenReaderWhileItIsCovered() async throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            let cover = try #require(delegate.cover)
            let window = try #require(delegate.window)
            #expect(window.accessibilityElementsHidden)
            #expect(!cover.accessibilityElementsHidden)

            delegate.sceneDidBecomeActive(scene)
            #expect(!window.accessibilityElementsHidden)

            delegate.sceneWillResignActive(scene)
            #expect(window.accessibilityElementsHidden)
            delegate.sceneDidBecomeActive(scene)
            #expect(!window.accessibilityElementsHidden)

            window.traitOverrides.sceneCaptureState = .active
            try await Mounted.painted(window) { !cover.isHidden }
            #expect(window.accessibilityElementsHidden)

            window.traitOverrides.sceneCaptureState = .inactive
            try await Mounted.painted(window) { cover.isHidden }
            #expect(!window.accessibilityElementsHidden)
        }

        /// El teclado queda por encima de la tapa: al empezar una grabación, lo
        /// que se estuviera escribiendo en el campo tapado se deja de escribir.
        @Test func recordingTheScreenEndsTheWritingInTheCoveredField() async throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            let cover = try #require(delegate.cover)
            let window = try #require(delegate.window)
            delegate.sceneDidBecomeActive(scene)
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }
            let field = try #require(Mounted.find(UITextField.self, in: window).first)
            field.becomeFirstResponder()
            try #require(field.isFirstResponder)

            window.traitOverrides.sceneCaptureState = .active
            try await Mounted.painted(window) { !cover.isHidden }

            #expect(!field.isFirstResponder)
        }

        /// Duodécima auditoría, menor 3. La escena puede conectarse con la
        /// pantalla ya grabándose o duplicándose: la tapa sigue puesta aunque
        /// la aplicación pase a estar delante.
        @Test func sceneConnectedWhileTheScreenIsRecordedStaysCovered() async throws {
            let scene = try Mounted.scene()
            scene.traitOverrides.sceneCaptureState = .active
            defer { scene.traitOverrides.remove(UITraitSceneCaptureState.self) }
            let delegate = mounted.delegate()
            delegate.connect(scene, delivered: [])
            defer { delegate.sceneDidDisconnect(scene) }
            let cover = try #require(delegate.cover)
            let window = try #require(delegate.window)

            delegate.sceneDidBecomeActive(scene)

            #expect(!cover.isHidden)
            #expect(window.accessibilityElementsHidden)

            // El control: al dejar de grabarse, la tapa se quita.
            scene.traitOverrides.sceneCaptureState = .inactive
            try await Mounted.painted(window) { cover.isHidden }
        }

        /// La escena de la aplicación que aloja las pruebas la conectó el
        /// sistema: tiene su ventana con la pantalla y su tapa.
        @Test func sceneTheSystemConnectsHasItsWindowAndItsCover() throws {
            let delegate = try #require(try Mounted.scene().delegate as? SceneDelegate)

            #expect(delegate.window?.rootViewController is UIHostingController<RootView>)
            #expect(delegate.window?.isHidden == false)
            #expect(delegate.cover != nil)
        }

        /// Dejar de grabar no quita el teclado: lo que se escribe entonces no
        /// se interrumpe.
        @Test func endOfTheRecordingDoesNotEndTheWriting() async throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            let cover = try #require(delegate.cover)
            let window = try #require(delegate.window)
            delegate.sceneDidBecomeActive(scene)
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }
            let field = try #require(Mounted.find(UITextField.self, in: window).first)
            window.traitOverrides.sceneCaptureState = .active
            try await Mounted.painted(window) { !cover.isHidden }
            field.becomeFirstResponder()
            try #require(field.isFirstResponder)

            window.traitOverrides.sceneCaptureState = .inactive
            try await Mounted.painted(window) { cover.isHidden }

            #expect(field.isFirstResponder)
            field.resignFirstResponder()
        }

        /// Una escena cerrada ya no tiene pantalla: lo que le entreguen
        /// después no se abre.
        @Test func closedSceneOpensNothingDeliveredToIt() throws {
            let (delegate, scene) = try connected()
            delegate.sceneDidDisconnect(scene)
            mounted.stage.settle()
            let opened = mounted.documents.opened

            delegate.opened([delivery])
            mounted.stage.settle()

            #expect(mounted.documents.opened == opened)
            #expect(mounted.shell.state.screen == .home)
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

        /// «Abrir con» de otra aplicación con esta ya abierta. El sistema no
        /// deja crear un `UIOpenURLContext`: se prueba lo que el delegado hace
        /// con las direcciones que saca de ellos.
        @Test func documentDeliveredWithTheSceneAlreadyOpenIsOpened() throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            #expect(mounted.documents.opened.isEmpty)

            delegate.opened([delivery])
            mounted.stage.settle()

            #expect(mounted.documents.log == ["sweep", "source"])
            #expect(mounted.documents.opened == [delivery])
            #expect(mounted.shell.state.verified)
        }

        /// Undécima auditoría, menor 4. «Abrir un archivo» enseña el selector
        /// de documentos del sistema, y el documento que este entrega es el
        /// que se abre.
        @Test func openAFileAsksTheSystemForADocumentAndOpensTheOneItGives() async throws {
            let (delegate, scene) = try connected()
            defer { delegate.sceneDidDisconnect(scene) }
            delegate.sceneDidBecomeActive(scene)
            let window = try #require(delegate.window)
            let title = mounted.shell.catalog.text(.openFile)
            let chosen = try Fixtures.url("interop/01-inicial.slines")
            try await Mounted.painted(window) { Mounted.button(title, in: window) != nil }
            #expect(window.rootViewController?.presentedViewController == nil)

            try Mounted.press(Mounted.button(title, in: window))
            // El selector es de otro proceso y tarda en aparecer.
            try await Mounted.painted(window, rounds: 6000) {
                window.rootViewController?.presentedViewController != nil
            }
            let picker = try #require(
                window.rootViewController?.presentedViewController as? UIDocumentPickerViewController)
            #expect(mounted.documents.opened.isEmpty)

            picker.delegate?.documentPicker?(picker, didPickDocumentsAt: [chosen])
            try await Mounted.painted(window) { !mounted.documents.opened.isEmpty }
            mounted.stage.settle()

            #expect(mounted.documents.opened == [chosen])
            #expect(mounted.shell.state.verified)
            picker.dismiss(animated: false)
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
        private let previews = Previews()
        private let heard = Heard()

        /// La imagen de pega de una cámara.
        final class MarkedPreview: UIView {}

        /// Las imágenes de cámara que la pantalla ha pedido.
        @MainActor
        final class Previews {
            var asked: [Camera] = []
            var made: [MarkedPreview] = []
        }

        /// Lo que la pantalla ha pedido anunciar al lector de pantalla.
        @MainActor
        final class Heard {
            var said: [String] = []
            var languages: [String?] = []
            var screenChanges = 0

            func times(_ text: String) -> Int {
                said.count { $0 == text }
            }
        }

        private func window(_ size: CGSize = CGSize(width: 390, height: 844)) -> UIWindow {
            let window = UIWindow(frame: CGRect(origin: .zero, size: size))
            let root = RootView(
                shell: mounted.shell,
                previews: { [previews] camera in
                    let preview = MarkedPreview()
                    previews.asked.append(camera)
                    previews.made.append(preview)
                    return preview
                }
            )
            .environment(\.announce) { [heard] text, language in
                heard.said.append(text)
                heard.languages.append(language)
            }
            .environment(\.screenChanged) { [heard] in heard.screenChanges += 1 }
            window.rootViewController = UIHostingController(rootView: root)
            window.isHidden = false
            return window
        }

        /// La misma pantalla en una ventana de la escena: solo en una así un
        /// campo puede tener el teclado.
        private func scenic() throws -> UIWindow {
            let window = UIWindow(windowScene: try Mounted.scene())
            window.frame = CGRect(x: 0, y: 0, width: 390, height: 844)
            window.rootViewController = UIHostingController(
                rootView: RootView(shell: mounted.shell, previews: { _ in nil }))
            window.isHidden = false
            window.makeKey()
            return window
        }

        // MARK: - Botones

        /// Undécima auditoría, menor 4: cada botón se pulsa en la pantalla
        /// montada, y lo que ocurre es lo que su vista le dio por acción.
        @Test func readCodesOnTheHomeScreenStartsTheReading() async throws {
            heard.screenChanges = 0
            let window = window()
            defer { window.isHidden = true }
            mounted.shell.foreground(true)
            let title = mounted.shell.catalog.text(.scanCodes)
            try await Mounted.painted(window) { Mounted.button(title, in: window) != nil }

            try Mounted.press(Mounted.button(title, in: window))

            #expect(mounted.shell.state.screen == .scan)
            try await Mounted.painted(window) { heard.screenChanges == 1 }
            #expect(heard.screenChanges == 1)
            #expect(mounted.cameras.count == 1 && mounted.cameras.first?.on == true)
        }

        @Test func checkAnotherOnTheVerdictReturnsHomeAndForgetsIt() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.stage.openAndVerify()
            let title = mounted.shell.catalog.text(.again)
            try await Mounted.painted(window) { Mounted.button(title, in: window) != nil }
            // Con un recibo a la vista la acción principal es cotejar, no esta.
            #expect(Mounted.button(title, in: window)?.configuration?.baseBackgroundColor == Theme.brandTextColor)

            try Mounted.press(Mounted.button(title, in: window))
            mounted.stage.settle()

            #expect(mounted.shell.state.screen == .home && mounted.shell.state.report == nil)
            #expect(!mounted.stage.engine.holdsReceipt)
        }

        /// «Cotejar» está apagado sin nada escrito y coteja lo que hay escrito.
        @Test func compareOnTheVerdictComparesWhatIsWrittenAndIsOffWithNothingWritten() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.stage.openAndVerify()
            let title = mounted.shell.catalog.text(.compare)
            try await Mounted.painted(window) { Mounted.button(title, in: window) != nil }
            #expect(Mounted.button(title, in: window)?.isEnabled == false)

            let field = try #require(Mounted.find(UITextField.self, in: window).first)
            field.text = "abc"
            field.sendActions(for: .editingChanged)
            try await Mounted.painted(window) { Mounted.button(title, in: window)?.isEnabled == true }
            #expect(!mounted.stage.engine.calls.contains { $0.hasPrefix("compare") })

            try Mounted.press(Mounted.button(title, in: window))
            mounted.stage.settle()

            #expect(mounted.stage.engine.calls.last == "compare abc")
            #expect(mounted.shell.state.comparison.status == .matched)
        }

        /// El botón principal lleva el color de la marca con el texto en
        /// blanco, y el secundario el color de la marca en el texto; los dos,
        /// con el tamaño grande del sistema, ocupan el ancho de la página.
        @Test func buttonsOfTheHomeScreenCarryTheColoursOfTheBrand() async throws {
            let window = window()
            defer { window.isHidden = true }
            let open = mounted.shell.catalog.text(.openFile)
            let scan = mounted.shell.catalog.text(.scanCodes)
            try await Mounted.painted(window) { Mounted.button(scan, in: window).map { $0.bounds.width > 0 } == true }
            let main = try #require(Mounted.button(open, in: window)?.configuration)
            let other = try #require(Mounted.button(scan, in: window)?.configuration)

            #expect(main.baseBackgroundColor == Theme.brandColor && main.baseForegroundColor == .white)
            #expect(
                other.baseBackgroundColor == Theme.brandTextColor && other.baseForegroundColor == Theme.brandTextColor)
            #expect(main.buttonSize == .large && other.buttonSize == .large)
            #expect(main.background.backgroundColor != other.background.backgroundColor)
            for title in [open, scan] {
                let button = try #require(Mounted.button(title, in: window))
                #expect(button.bounds.width == 350 && button.bounds.height == 52)
                #expect(button.contentCompressionResistancePriority(for: .horizontal) == .defaultLow)
            }
        }

        /// El inicio enseña que trabaja mientras lee un archivo, y solo entonces.
        @Test func homeShowsItIsWorkingOnlyWhileItIs() async throws {
            let window = window()
            defer { window.isHidden = true }
            let system = mounted.shell.catalog.text(.languageSystem)
            try await Mounted.painted(window) { Mounted.button(system, in: window) != nil }
            #expect(Mounted.find(UIActivityIndicatorView.self, in: window).isEmpty)

            mounted.stage.presenter.open(FakeSource())
            #expect(mounted.shell.state.notice == .working)
            try await Mounted.painted(window) { !Mounted.find(UIActivityIndicatorView.self, in: window).isEmpty }

            mounted.shell.home()
            try await Mounted.painted(window) { Mounted.find(UIActivityIndicatorView.self, in: window).isEmpty }
        }

        /// Decimotercera auditoría, menor 5. El selector ofrece el idioma del
        /// sistema y cada idioma que trae la aplicación, con su nombre en ese
        /// idioma y marcado el que está elegido; el que se elige en él es el
        /// que la pantalla pasa a usar.
        @Test func languageSelectorOffersEachLanguageInItsOwnNameAndChoosesTheOnePicked() async throws {
            let window = window()
            defer { window.isHidden = true }
            let system = mounted.shell.catalog.text(.languageSystem)
            try await Mounted.painted(window) { Mounted.button(system, in: window)?.menu != nil }
            let selector = try #require(Mounted.button(system, in: window))
            let offered = try #require(selector.menu).children.compactMap { $0 as? UIAction }

            #expect(selector.accessibilityLabel == mounted.shell.catalog.text(.languageLabel))
            #expect(selector.accessibilityValue == system)
            #expect(selector.bounds.height >= Theme.targetHeight)
            #expect(mounted.shell.languages == [.spanish, .catalan, .valencian, .aranese])
            #expect(offered.map(\.title) == [system, "Castellano", "Català", "Valencià", "Aranés"])
            #expect(offered.map(\.state) == [.on, .off, .off, .off, .off])

            selector.sendAction(try #require(offered.first { $0.title == "Valencià" }))
            try await Mounted.painted(window) { Mounted.button("Valencià", in: window)?.menu != nil }

            #expect(mounted.shell.language == .valencian)
            let selected = try #require(Mounted.button("Valencià", in: window))
            #expect(selected.accessibilityLabel == mounted.shell.catalog.text(.languageLabel))
            #expect(selected.accessibilityValue == "Valencià")
            let chosen = try #require(selected.menu)
            #expect(chosen.children.compactMap { ($0 as? UIAction)?.state } == [.off, .off, .off, .on, .off])
        }

        /// Lo que cuenta la prueba del botón que cambia de acción.
        @MainActor
        @Observable
        final class Counter {
            var step = 1
            var text = ""
            @ObservationIgnored var pressed: [Int] = []
        }

        /// Un botón cuya acción depende de un valor que cambia.
        struct Stepping: View {
            let counter: Counter

            var body: some View {
                ActionButton(title: "paso", action: { [counter, step = counter.step] in counter.pressed.append(step) })
                    .id("fijo")
                Text(verbatim: String(counter.step))
            }
        }

        /// Un campo cuyo destino depende de un valor que cambia.
        struct Retyping: View {
            let counter: Counter

            var body: some View {
                ReferenceField(
                    text: "", label: "campo",
                    typed: { [counter, step = counter.step] _ in counter.pressed.append(step) },
                    done: { [counter, step = counter.step] in counter.pressed.append(-step) })
                Text(verbatim: String(counter.step))
            }
        }

        /// Un campo cuya referencia viene de fuera, en una vista que se repinta
        /// también cuando la referencia no cambia.
        struct Rewritten: View {
            let counter: Counter

            var body: some View {
                ReferenceField(text: counter.text, label: "campo \(counter.step)", typed: { _ in }, done: {})
            }
        }

        /// Decimotercera auditoría, menor 5. El campo solo se escribe cuando
        /// la referencia del estado es otra: repintarlo con la misma no lo
        /// toca, y así el cursor se queda donde la persona lo tiene. Cada
        /// escritura se cuenta en el propio campo.
        @Test func fieldIsWrittenOnlyWhenItsReferenceIsAnotherOne() async throws {
            let counter = Counter()
            let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
            window.rootViewController = UIHostingController(rootView: Rewritten(counter: counter))
            window.isHidden = false
            defer { window.isHidden = true }
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }
            let field = try #require(Mounted.find(UITextField.self, in: window).first)
            try await Mounted.painted(window) { field.accessibilityLabel == "campo 1" }
            let written = OSAllocatedUnfairLock(initialState: 0)
            let watching = field.observe(\.text) { _, _ in written.withLock { $0 += 1 } }
            defer { watching.invalidate() }

            counter.text = "abc"
            try await Mounted.painted(window) { field.text == "abc" }
            #expect(written.withLock { $0 } == 1)

            counter.step = 2
            try await Mounted.painted(window) { field.accessibilityLabel == "campo 2" }
            #expect(field.text == "abc")
            #expect(written.withLock { $0 } == 1)
        }

        /// El campo entrega lo escrito, y «Hecho», a quien la vista le dice
        /// ahora, no a quien le dijo al crearlo.
        @Test func fieldHandsWhatIsTypedToWhoeverItsViewSaysNow() async throws {
            let counter = Counter()
            let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
            window.rootViewController = UIHostingController(rootView: Retyping(counter: counter))
            window.isHidden = false
            defer { window.isHidden = true }
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }
            let field = try #require(Mounted.find(UITextField.self, in: window).first)
            field.sendActions(for: .editingChanged)
            #expect(counter.pressed == [1])

            counter.step = 2
            try await Mounted.settled(window, rounds: 20)

            field.sendActions(for: .editingChanged)
            _ = field.delegate?.textFieldShouldReturn?(field)
            #expect(counter.pressed == [1, 2, -2])
        }

        /// El botón es el mismo al repintar la vista, y ejecuta la acción que
        /// la vista le da ahora, no la que le dio al crearlo.
        @Test func buttonRunsTheActionItsViewGivesItNowNotTheFirstOne() async throws {
            let counter = Counter()
            let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
            window.rootViewController = UIHostingController(rootView: Stepping(counter: counter))
            window.isHidden = false
            defer { window.isHidden = true }
            try await Mounted.painted(window) { Mounted.button("paso", in: window) != nil }
            let button = try #require(Mounted.button("paso", in: window))
            try Mounted.press(button)
            #expect(counter.pressed == [1])

            counter.step = 2
            try await Mounted.settled(window, rounds: 20)

            #expect(Mounted.button("paso", in: window) === button)
            try Mounted.press(button)
            #expect(counter.pressed == [1, 2])
        }

        /// Duodécima auditoría, menor 2. El botón ocupa todo el ancho de la
        /// página, nunca mide menos que su objetivo táctil y su letra es la del
        /// tamaño que la persona ha elegido: al cambiarlo con la pantalla
        /// abierta crece, y el título, que ya no cabe en una línea, se ve entero.
        @Test func buttonFollowsTheTextSizeThePersonChoseAndIsNeverShorterThanItsTarget() async throws {
            let title = "Título sintético bastante largo"
            let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
            let root = UIHostingController(rootView: ActionButton(title: title, action: {}).padding(20))
            root.traitOverrides.preferredContentSizeCategory = .large
            window.rootViewController = root
            window.isHidden = false
            defer { window.isHidden = true }
            try await Mounted.painted(window) { Mounted.button(title, in: window).map { $0.bounds.height > 0 } == true }
            let button = try #require(Mounted.button(title, in: window))
            let standard = try #require(button.titleLabel?.font)

            #expect(standard == Self.headline(.large))
            #expect(button.bounds.width == 350)
            #expect(button.bounds.height == 52)
            #expect(try Self.titleHeight(button) < standard.lineHeight * 1.5)

            root.traitOverrides.preferredContentSizeCategory = .accessibilityExtraExtraExtraLarge
            try await Mounted.painted(window) {
                button.titleLabel?.font == Self.headline(.accessibilityExtraExtraExtraLarge)
            }
            let label = try #require(button.titleLabel)
            let largest = try #require(label.font)
            let needed = try Self.titleHeight(button)
            try await Mounted.painted(window) { button.bounds.height > needed }

            #expect(largest.pointSize > standard.pointSize * 2)
            #expect(button.bounds.width == 350)
            #expect(needed > largest.lineHeight * 2.5)
            #expect(label.bounds.height >= needed - 1)
            #expect(button.bounds.contains(label.frame))
            let style =
                label.attributedText?.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle
            #expect(style?.alignment == .center)
        }

        private static func headline(_ size: UIContentSizeCategory) -> UIFont {
            UIFont.preferredFont(
                forTextStyle: .headline, compatibleWith: UITraitCollection(preferredContentSizeCategory: size))
        }

        /// Alto que necesita el título del botón, con su letra, en el ancho que tiene.
        private static func titleHeight(_ button: UIButton) throws -> CGFloat {
            let label = try #require(button.titleLabel)
            let title = try #require(label.text)
            return (title as NSString).boundingRect(
                with: CGSize(width: label.bounds.width, height: .greatestFiniteMagnitude),
                options: [.usesLineFragmentOrigin, .usesFontLeading], attributes: [.font: label.font as Any],
                context: nil
            ).height
        }

        // MARK: - Lectura

        /// De pie y apaisada: la pantalla de lectura pinta la imagen de su
        /// cámara, la que le da la raíz de composición, y al pulsar «Cancelar»
        /// se va y la cámara se suelta.
        @Test(arguments: [CGSize(width: 390, height: 844), CGSize(width: 844, height: 390)])
        func readingShowsTheImageOfItsCameraAndCancellingTakesItAway(size: CGSize) async throws {
            let window = window(size)
            defer { window.isHidden = true }
            mounted.shell.foreground(true)
            #expect(Mounted.find(MarkedPreview.self, in: window).isEmpty)

            mounted.shell.scan()
            let camera = try #require(mounted.cameras.first)
            try await Mounted.painted(window) { !Mounted.find(MarkedPreview.self, in: window).isEmpty }

            let shown = Mounted.find(MarkedPreview.self, in: window)
            #expect(shown.count == 1)
            #expect(previews.made.contains { $0 === shown.first })
            #expect(!previews.asked.isEmpty && previews.asked.allSatisfy { $0 === camera })
            #expect(shown.first?.backgroundColor == .black)
            #expect(shown.first.map { $0.bounds.width > 0 && $0.bounds.height > 0 } == true)
            // La imagen, de 16:9, va a un lado con la pantalla apaisada y encima de
            // «Cancelar», girada, de pie; nunca ocupa más de lo que le toca.
            let image = try #require(shown.first.map { $0.convert($0.bounds, to: nil) })
            let cancel = try #require(Mounted.button(mounted.shell.catalog.text(.scanCancel), in: window))
            let button = cancel.convert(cancel.bounds, to: nil)
            if size.width > size.height {
                #expect(abs(image.width / image.height - 16.0 / 9.0) < 0.01)
                #expect(image.maxX <= button.minX)
                #expect(abs(button.width - (size.width * 0.45 - 40)) < 1)
            } else {
                #expect(abs(image.width / image.height - 9.0 / 16.0) < 0.01)
                #expect(image.maxY <= button.minY)
                #expect(image.height <= size.height * 0.55 + 1)
                #expect(button.width == 350)
            }

            try Mounted.press(Mounted.button(mounted.shell.catalog.text(.scanCancel), in: window))
            try await Mounted.painted(window) { Mounted.find(MarkedPreview.self, in: window).isEmpty }

            #expect(mounted.shell.state.screen == .home)
            #expect(camera.stopped == 1)
            #expect(mounted.cameras.count == 1)
        }

        /// Sin leer no se pide la imagen de ninguna cámara.
        @Test func noCameraImageIsAskedForOutsideTheReading() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.shell.foreground(true)
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }

            #expect(previews.asked.isEmpty && mounted.cameras.isEmpty)
        }

        // MARK: - Anuncios

        /// Hallazgo M4 de la novena auditoría, hasta la vista: cotejar otra
        /// vez la misma referencia da el mismo texto, y se vuelve a anunciar.
        @Test func comparingTheSameReferenceAgainIsAnnouncedAgainInItsLanguage() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.shell.choose(.catalan)
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }
            let matched = mounted.shell.catalog.text(.compareMatched)
            #expect(heard.times(matched) == 0)

            mounted.shell.typed("abc")
            mounted.shell.compare()
            mounted.stage.settle()
            try await Mounted.painted(window) { heard.times(matched) == 1 }

            mounted.shell.compare()
            mounted.stage.settle()
            try await Mounted.painted(window) { heard.times(matched) == 2 }

            // Y una vez cada una: pintar de nuevo no repite el anuncio.
            try await Mounted.settled(window, rounds: 20)
            #expect(heard.times(matched) == 2)
            #expect(heard.languages.allSatisfy { $0 == "ca" })
        }

        @Test func noticeOfTheHomeScreenIsAnnouncedOnceWithTheSystemVoice() async throws {
            let window = window()
            defer { window.isHidden = true }
            let notice = mounted.shell.catalog.text(.fileUnreadable)
            try await Mounted.settled(window, rounds: 5)
            #expect(heard.said.isEmpty)

            mounted.shell.chosen(.failure(CocoaError(.fileReadNoPermission)))
            try await Mounted.painted(window) { heard.times(notice) == 1 }

            try await Mounted.settled(window, rounds: 20)
            #expect(heard.said == [notice])
            #expect(heard.languages == [nil])
        }

        // MARK: - Veredicto

        @Test func checkedDeliveryShowsItsRevealedTextAndTheFieldToCompare() async throws {
            let window = window()
            defer { window.isHidden = true }
            #expect(Mounted.find(UITextField.self, in: window).isEmpty)

            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(SensitiveTextView.self, in: window).isEmpty }

            #expect(
                Mounted.find(SensitiveTextView.self, in: window).map(\.text) == ["Si haces eso, no vuelvas mañana."])
            // El texto ocupa el ancho de la página y el alto que necesita.
            let text = try #require(Mounted.find(SensitiveTextView.self, in: window).first)
            #expect(text.bounds.width == 350 && text.bounds.height >= text.font.map(\.lineHeight) ?? 1000)
            #expect(Mounted.find(UITextField.self, in: window).count == 1)
        }

        /// Un texto revelado largo ocupa las líneas que necesita en el ancho
        /// de la página: se ve entero, sin desplazarlo.
        @Test func longRevealedTextTakesTheLinesItNeeds() async throws {
            let window = window()
            defer { window.isHidden = true }
            let long = String(repeating: "palabra sintética ", count: 40)
            mounted.stage.engine.file =
                "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":"
                + "[{\"position\":1,\"alias\":[{\"text\":\"B\"}],\"text\":[{\"text\":\"\(long)\"}]}]}"

            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(SensitiveTextView.self, in: window).isEmpty }
            let text = try #require(Mounted.find(SensitiveTextView.self, in: window).first)
            try await Mounted.painted(window) { text.bounds.height > 0 }
            let needed = text.sizeThatFits(CGSize(width: 350, height: CGFloat.greatestFiniteMagnitude)).height
            let line = try #require(text.font?.lineHeight)

            #expect(text.bounds.width == 350)
            #expect(needed > line * 5)
            #expect(abs(text.bounds.height - needed) < 1)
        }

        /// Sin idiomas que ofrecer no hay selector de idioma.
        @Test func noLanguageSelectorWhenTheApplicationBringsNoLanguages() async throws {
            struct OnlyTheSystem: Catalogs {
                let languages: [Language] = []

                func catalog(_ language: Language?) -> Catalog {
                    BundleCatalogs(app: Fixtures.bundle).catalog(nil)
                }
            }
            let shell = Shell(
                presenter: mounted.stage.presenter, access: mounted.access,
                cameras: { limit, listener in FakeCamera(pixelLimit: limit, listener: listener) },
                documents: mounted.documents, catalogs: OnlyTheSystem(),
                memory: StoredLanguage(defaults: UserDefaults(suiteName: "pruebas-\(UUID().uuidString)") ?? .standard),
                clipboard: mounted.clipboard, main: mounted.stage.main.executor)
            let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
            window.rootViewController = UIHostingController(rootView: RootView(shell: shell, previews: { _ in nil }))
            window.isHidden = false
            defer { window.isHidden = true }
            let scan = shell.catalog.text(.scanCodes)
            try await Mounted.painted(window) { Mounted.button(scan, in: window) != nil }
            try await Mounted.settled(window, rounds: 10)

            // Los dos botones de las acciones y ninguno más: el selector es otro.
            #expect(Mounted.find(UIButton.self, in: window).count == 2)

            // El control: con idiomas, el selector está.
            let other = self.window()
            defer { other.isHidden = true }
            try await Mounted.painted(other) { Mounted.find(UIButton.self, in: other).count == 3 }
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
            // Sin recibo, lo único que queda por hacer es comprobar otra: es la acción principal.
            let again = Mounted.button(mounted.shell.catalog.text(.again), in: window)
            #expect(again?.configuration?.baseBackgroundColor == Theme.brandColor)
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

        /// «Hecho» en el teclado coteja lo escrito, como el botón, y lo guarda.
        @Test func doneOnTheKeyboardComparesWhatIsWritten() async throws {
            let window = try scenic()
            defer { window.isHidden = true }
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(UITextField.self, in: window).isEmpty }
            let field = try #require(Mounted.find(UITextField.self, in: window).first)
            try #require(field.becomeFirstResponder())
            field.text = "abc"
            field.sendActions(for: .editingChanged)

            #expect(field.delegate?.textFieldShouldReturn?(field) == true)
            #expect(!field.isFirstResponder)
            mounted.stage.settle()

            #expect(mounted.stage.engine.calls.last == "compare abc")
            #expect(mounted.shell.state.comparison.status == .matched)
        }

        /// Lo que se copia del texto revelado llega al portapapeles que la
        /// raíz de composición dio a la pantalla, y a ningún otro.
        @Test func copyingFromTheRevealedTextGoesToTheClipboardOfTheScreen() async throws {
            let window = window()
            defer { window.isHidden = true }
            mounted.stage.engine.file = Fixtures.contract("verified-marked.json")
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { !Mounted.find(SensitiveTextView.self, in: window).isEmpty }
            let text = try #require(Mounted.find(SensitiveTextView.self, in: window).first)
            let written = UIPasteboard.general.changeCount

            text.selectAll(nil)
            text.copy(nil)

            #expect(mounted.clipboard.copied == ["abc[U+202E]dcba"])
            #expect(UIPasteboard.general.changeCount == written)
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
