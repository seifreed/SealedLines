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
}
