import SwiftUI
import UIKit

/// La única ventana de SealedLines Verify. Recibe lo que le entrega el sistema
/// (un archivo de otra aplicación, el paso a segundo plano, el cierre) y lo
/// pasa a `Shell`; lo que el `Presenter` decide lo pinta SwiftUI. No verifica ni
/// guarda nada.
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    private var shell: Shell?
    /// Tapa el contenido cuando la aplicación no está delante o la pantalla se
    /// está grabando o duplicando.
    private var cover: UIWindow?
    private var active = false

    func scene(
        _ scene: UIScene, willConnectTo session: UISceneSession, options connectionOptions: UIScene.ConnectionOptions
    ) {
        guard let scene = scene as? UIWindowScene else {
            return
        }
        let shell = AppServices.shared.newShell()
        self.shell = shell
        let window = UIWindow(windowScene: scene)
        let root = UIHostingController(rootView: RootView(shell: shell))
        root.registerForTraitChanges([UITraitSceneCaptureState.self]) { [weak self] (_: UIViewController, _) in
            self?.updateCover()
        }
        window.rootViewController = root
        window.makeKeyAndVisible()
        self.window = window
        cover = Self.makeCover(scene)
        updateCover()
        open(connectionOptions.urlContexts)
    }

    /// «Abrir con» o «Compartir» de otra aplicación, con esta ya abierta.
    func scene(_ scene: UIScene, openURLContexts contexts: Set<UIOpenURLContext>) {
        open(contexts)
    }

    func sceneWillEnterForeground(_ scene: UIScene) {
        shell?.foreground(true)
    }

    func sceneDidBecomeActive(_ scene: UIScene) {
        active = true
        updateCover()
    }

    /// El selector de aplicaciones enseña y fotografía la ventana desde este
    /// momento: el contenido se tapa antes.
    func sceneWillResignActive(_ scene: UIScene) {
        active = false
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
        window = nil
        cover = nil
    }

    /// El sistema no recibe ninguna actividad con la que restaurar la pantalla.
    func stateRestorationActivity(for scene: UIScene) -> NSUserActivity? {
        nil
    }

    private func open(_ contexts: Set<UIOpenURLContext>) {
        // Una entrega cada vez: la sesión del núcleo guarda un solo recibo.
        if let url = contexts.first?.url {
            shell?.open(url)
        }
    }

    private func updateCover() {
        let captured = window?.traitCollection.sceneCaptureState == .active
        cover?.isHidden = active && !captured
    }

    /// Ventana opaca por encima de todo, sin nada del contenido.
    private static func makeCover(_ scene: UIWindowScene) -> UIWindow {
        let cover = UIWindow(windowScene: scene)
        cover.windowLevel = .alert + 1
        cover.isUserInteractionEnabled = false
        cover.rootViewController = UIHostingController(rootView: CoverView())
        cover.accessibilityElementsHidden = true
        return cover
    }
}
