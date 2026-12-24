import SwiftUI
import UIKit

/// La única ventana de SealedLines Verify. Recibe lo que le entrega el sistema
/// (un archivo de otra aplicación, el paso a segundo plano, el cierre) y lo
/// pasa a `Shell`; lo que el `Presenter` decide lo pinta SwiftUI. No verifica,
/// no guarda nada y no decide nada: cuándo se tapa el contenido lo dice
/// `PrivacyCover`, y qué se hace con lo entregado, `Shell`.
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    /// Crea la pantalla de la escena y la imagen de su cámara. Las pruebas
    /// ponen las suyas.
    var makeShell: @MainActor () -> Shell = { AppServices.shared.newShell() }
    var previews: CameraPreviews = AppServices.shared.previews
    private var shell: Shell?
    /// Tapa el contenido cuando la aplicación no está delante o la pantalla se
    /// está grabando o duplicando.
    private(set) var cover: UIWindow?
    private var privacy = PrivacyCover()

    func scene(
        _ scene: UIScene, willConnectTo session: UISceneSession, options connectionOptions: UIScene.ConnectionOptions
    ) {
        guard let scene = scene as? UIWindowScene else {
            return
        }
        connect(scene, delivered: connectionOptions.urlContexts.map(\.url))
    }

    /// Monta la ventana y su tapa en la escena y atiende lo que el sistema
    /// entrega al abrirla.
    func connect(_ scene: UIWindowScene, delivered: [URL]) {
        let shell = makeShell()
        self.shell = shell
        let window = UIWindow(windowScene: scene)
        let root = UIHostingController(rootView: RootView(shell: shell, previews: previews))
        root.registerForTraitChanges([UITraitSceneCaptureState.self]) { [weak self] (root: UIViewController, _) in
            self?.captured(root.traitCollection.sceneCaptureState == .active)
        }
        window.rootViewController = root
        window.makeKeyAndVisible()
        self.window = window
        cover = Self.makeCover(scene)
        captured(window.traitCollection.sceneCaptureState == .active)
        shell.launch(delivered: delivered)
    }

    /// «Abrir con» o «Compartir» de otra aplicación, con esta ya abierta.
    func scene(_ scene: UIScene, openURLContexts contexts: Set<UIOpenURLContext>) {
        opened(contexts.map(\.url))
    }

    /// Lo que otra aplicación entrega a la escena ya abierta.
    func opened(_ urls: [URL]) {
        shell?.deliver(urls)
    }

    func sceneWillEnterForeground(_ scene: UIScene) {
        shell?.foreground(true)
    }

    func sceneDidBecomeActive(_ scene: UIScene) {
        privacy.activate(true)
        updateCover()
    }

    /// El selector de aplicaciones enseña y fotografía la ventana desde este
    /// momento: el contenido se tapa antes.
    func sceneWillResignActive(_ scene: UIScene) {
        privacy.activate(false)
        updateCover()
    }

    /// Otra aplicación delante: la lectura con la cámara termina. Un veredicto
    /// a la vista se conserva en memoria, porque el paso siguiente es cotejar la
    /// referencia, que a menudo llega por otra aplicación del mismo teléfono.
    func sceneDidEnterBackground(_ scene: UIScene) {
        shell?.foreground(false)
    }

    func sceneDidDisconnect(_ scene: UIScene) {
        shell?.close()
        shell = nil
        window?.isHidden = true
        window = nil
        cover?.isHidden = true
        cover = nil
    }

    /// El sistema no recibe ninguna actividad con la que restaurar la pantalla.
    func stateRestorationActivity(for scene: UIScene) -> NSUserActivity? {
        nil
    }

    /// La pantalla empieza a grabarse o a duplicarse, o deja de hacerlo. La
    /// aplicación sigue activa mientras dura: lo que se estuviera escribiendo
    /// se deja de escribir, porque el teclado queda por encima de la tapa.
    private func captured(_ captured: Bool) {
        privacy.capture(captured)
        if captured {
            window?.endEditing(true)
        }
        updateCover()
    }

    /// Lo tapado no se ve, no se toca y no se oye: la tapa es la ventana de más
    /// arriba y se queda con los toques, y el lector de pantalla no encuentra
    /// nada en la ventana del contenido mientras está tapada.
    private func updateCover() {
        cover?.isHidden = !privacy.covers
        window?.accessibilityElementsHidden = privacy.covers
    }

    /// Ventana opaca por encima de todo, sin nada del contenido. Recibe los
    /// toques, que no llegan a lo que tapa, y al lector de pantalla le dice
    /// solo el nombre de la aplicación.
    private static func makeCover(_ scene: UIWindowScene) -> UIWindow {
        let cover = UIWindow(windowScene: scene)
        cover.windowLevel = .alert + 1
        cover.rootViewController = UIHostingController(rootView: CoverView())
        return cover
    }
}
