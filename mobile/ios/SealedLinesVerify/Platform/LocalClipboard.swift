import UIKit
import UniformTypeIdentifiers

/// El portapapeles del sistema, solo en este dispositivo: lo copiado es texto
/// plano y se marca para que el portapapeles universal no lo lleve a los demás
/// equipos de la persona.
struct LocalClipboard: Clipboard {
    /// Pone unos elementos en un portapapeles, con sus opciones.
    typealias Put = @MainActor (_ items: [[String: Any]], _ options: [UIPasteboard.OptionsKey: Any]) -> Void

    private let put: Put

    /// - Parameter put: por omisión, el portapapeles general del sistema. Es
    ///   su método tal cual, sin nada en medio que pueda dejarse una opción.
    init(put: @escaping Put = UIPasteboard.general.setItems(_:options:)) {
        self.put = put
    }

    func copy(_ text: String) {
        put([[UTType.utf8PlainText.identifier: text]], [.localOnly: true])
    }
}
