import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    /// Solo el teclado del sistema. Un teclado de otra aplicación recibiría la
    /// referencia que la persona escribe para cotejar.
    func application(
        _ application: UIApplication,
        shouldAllowExtensionPointIdentifier extensionPointIdentifier: UIApplication.ExtensionPointIdentifier
    ) -> Bool {
        extensionPointIdentifier != .keyboard
    }

    /// Nada de la pantalla se guarda para restaurarlo después: ni el veredicto
    /// ni la referencia escrita salen de la memoria.
    func application(_ application: UIApplication, shouldSaveSecureApplicationState coder: NSCoder) -> Bool {
        false
    }

    func application(_ application: UIApplication, shouldRestoreSecureApplicationState coder: NSCoder) -> Bool {
        false
    }
}
