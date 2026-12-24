import UIKit
import UniformTypeIdentifiers

/// El portapapeles del sistema, solo en este dispositivo: lo copiado es texto
/// plano y se marca para que el portapapeles universal no lo lleve a los demás
/// equipos de la persona.
struct LocalClipboard: Clipboard {
    /// Escribe unos elementos en un portapapeles, con sus opciones.
    typealias Write = @MainActor (_ items: [[String: Any]], _ options: [UIPasteboard.OptionsKey: Any]) -> Void

    private let write: Write

    /// - Parameter write: por omisión, el portapapeles general del sistema
    init(write: @escaping Write = { UIPasteboard.general.setItems($0, options: $1) }) {
        self.write = write
    }

    func copy(_ text: String) {
        write([[UTType.utf8PlainText.identifier: text]], [.localOnly: true])
    }
}
