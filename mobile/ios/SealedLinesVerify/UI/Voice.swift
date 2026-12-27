import SwiftUI
import UIKit

/// El idioma con el que el lector de pantalla dice la aplicación. Con un
/// idioma elegido aquí que no es el del sistema, los textos están en un idioma
/// y la voz por omisión es la de otro: se le dice cuál usar.
@MainActor
enum Voice {
    /// La aplicación entera se dice en ese idioma; con `nil`, en el del sistema.
    static func speak(in language: String?, application: UIApplication = .shared) {
        application.accessibilityLanguage = language
    }

    /// Lo que se le pide decir al lector de pantalla para anunciar `text`.
    static func announcement(_ text: String, in language: String?) -> NSAttributedString {
        NSAttributedString(string: text, attributes: language.map { [.accessibilitySpeechLanguage: $0] } ?? [:])
    }

    /// Anuncia `text` a quien usa el lector de pantalla.
    static func announce(_ text: String, in language: String?) {
        UIAccessibility.post(notification: .announcement, argument: announcement(text, in: language))
    }

    /// Dice al lector de pantalla que lo que hay delante es otra pantalla:
    /// vuelve a empezar por arriba en vez de quedarse donde estaba.
    static func screenChanged() {
        AccessibilityNotification.ScreenChanged().post()
    }
}

/// Cómo se anuncia un texto a quien usa el lector de pantalla, en un idioma.
typealias Announce = @MainActor @Sendable (_ text: String, _ language: String?) -> Void

/// Quien anuncia los textos de estado; por omisión, el lector de pantalla.
private struct AnnounceKey: EnvironmentKey {
    static let defaultValue: Announce = Voice.announce(_:in:)
}

/// Cómo se dice al lector de pantalla que la pantalla es otra.
typealias ScreenChange = @MainActor @Sendable () -> Void

/// Quien dice que la pantalla es otra; por omisión, el lector de pantalla.
private struct ScreenChangeKey: EnvironmentKey {
    static let defaultValue: ScreenChange = Voice.screenChanged
}

extension EnvironmentValues {
    /// Quien anuncia los textos de estado. Las pruebas ponen el suyo.
    var announce: Announce {
        get { self[AnnounceKey.self] }
        set { self[AnnounceKey.self] = newValue }
    }

    /// Quien dice que la pantalla es otra. Las pruebas ponen el suyo.
    var screenChanged: ScreenChange {
        get { self[ScreenChangeKey.self] }
        set { self[ScreenChangeKey.self] = newValue }
    }
}
