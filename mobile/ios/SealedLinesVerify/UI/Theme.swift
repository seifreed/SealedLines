import SwiftUI
import UIKit

/// Colores y medidas de la aplicación. Los colores del sistema se adaptan solos
/// al tema claro u oscuro y al contraste aumentado; los propios tienen aquí sus
/// dos variantes.
enum Theme {
    /// Fondo de las acciones principales y de la tapa; el texto encima es blanco.
    static let brand = Color(
        uiColor: UIColor { traits in
            traits.userInterfaceStyle == .dark
                ? UIColor(red: 0x1F / 255, green: 0x7A / 255, blue: 0x6A / 255, alpha: 1)
                : UIColor(red: 0x15 / 255, green: 0x58 / 255, blue: 0x4C / 255, alpha: 1)
        })

    /// Texto e iconos con el color de la marca sobre el fondo de la pantalla.
    static let brandText = Color(uiColor: brandTextColor)

    static let brandTextColor = UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(red: 0x8F / 255, green: 0xD9 / 255, blue: 0xC8 / 255, alpha: 1)
            : UIColor(red: 0x15 / 255, green: 0x58 / 255, blue: 0x4C / 255, alpha: 1)
    }

    /// Código de un carácter señalado: mismo par en tema claro y oscuro.
    static let markColor = UIColor(red: 0xFF / 255, green: 0xE0 / 255, blue: 0x8A / 255, alpha: 1)
    static let onMarkColor = UIColor(red: 0x3A / 255, green: 0x2A / 255, blue: 0x00 / 255, alpha: 1)

    /// Ancho máximo de lectura en pantallas grandes.
    static let readableWidth: CGFloat = 640
    /// Alto mínimo de una acción: por encima del objetivo táctil recomendado.
    static let actionHeight: CGFloat = 52
}

/// Título de pantalla o de sección, que el lector de pantalla trata como encabezado.
struct Heading: View {
    let text: String
    var section = false

    var body: some View {
        Text(text)
            .font(section ? .title3.bold() : .title.bold())
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityAddTraits(.isHeader)
            .padding(.top, section ? 16 : 0)
    }
}

/// Párrafo de texto corriente.
struct Paragraph: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.body)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Acción a todo el ancho, con un objetivo táctil amplio.
struct ActionButton: View {
    let title: String
    var prominent = false
    /// Una acción que ahora no haría nada se ve apagada y así la dice el
    /// lector de pantalla.
    var enabled = true
    let action: () -> Void

    var body: some View {
        if prominent {
            button.buttonStyle(.borderedProminent).tint(Theme.brand)
        } else {
            button.buttonStyle(.bordered).tint(Theme.brandText)
        }
    }

    private var button: some View {
        Button(action: action) {
            Text(title)
                .font(.body.weight(.semibold))
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity, minHeight: Theme.actionHeight - 16)
        }
        .controlSize(.large)
        .disabled(!enabled)
    }
}

/// Texto de estado que cambia solo: quien no lo ve lo oye cuando aparece y
/// cuando cambia, una vez cada vez. `turn` distingue una respuesta nueva con el mismo texto que la
/// anterior (cotejar otra vez la misma referencia), que también se anuncia.
struct StatusText: View {
    let text: String?
    var turn = 0
    /// Idioma en el que está escrito, si no es el del sistema.
    let voice: String?
    @Environment(\.announce) private var announce

    var body: some View {
        if let text {
            Text(text)
                .font(.body.weight(.medium))
                .frame(maxWidth: .infinity, alignment: .leading)
                // Al aparecer y cada vez que cambia lo dicho.
                .onChange(of: Said(text: text, turn: turn), initial: true) { _, said in
                    announce(said.text, voice)
                }
        }
    }

    private struct Said: Equatable {
        let text: String
        let turn: Int
    }
}

/// Página con desplazamiento y ancho de lectura acotado.
struct Page<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                content
            }
            .frame(maxWidth: Theme.readableWidth)
            .padding(20)
            .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
    }
}

/// Lo que se ve en lugar del contenido cuando la aplicación no está delante.
struct CoverView: View {
    var body: some View {
        ZStack {
            Theme.brand.ignoresSafeArea()
            Text(verbatim: "SealedLines Verify")
                .font(.title2.bold())
                .foregroundStyle(.white)
        }
    }
}
