import UIKit
import UniformTypeIdentifiers

@MainActor
protocol PasteboardWriting {
    func put(_ items: [[String: Any]], options: [UIPasteboard.OptionsKey: Any])
}

extension UIPasteboard: PasteboardWriting {
    func put(_ items: [[String: Any]], options: [UIPasteboard.OptionsKey: Any]) {
        self.setItems(items, options: options)
    }
}

/// El portapapeles del sistema, solo en este dispositivo: lo copiado es texto
/// plano y se marca para que el portapapeles universal no lo lleve a los demás
/// equipos de la persona.
struct LocalClipboard: Clipboard {
    private let pasteboard: any PasteboardWriting

    init(pasteboard: any PasteboardWriting = UIPasteboard.general) {
        self.pasteboard = pasteboard
    }

    func copy(_ text: String) {
        pasteboard.put([[UTType.utf8PlainText.identifier: text]], options: [.localOnly: true])
    }
}
