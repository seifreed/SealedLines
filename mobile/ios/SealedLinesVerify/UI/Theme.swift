import SwiftUI
import UIKit

/// Colores y medidas de la aplicación. Los colores del sistema se adaptan solos
/// al tema claro u oscuro y al contraste aumentado; los propios tienen aquí sus
/// dos variantes.
enum Theme {
    /// Fondo de las acciones principales y de la tapa; el texto encima es blanco.
    static let brand = Color(uiColor: brandColor)
    static let brandColor = UIColor { traits in
        traits.userInterfaceStyle == .dark ? opaque(0x1F7A6A) : opaque(0x15584C)
    }

    /// Texto e iconos con el color de la marca sobre el fondo de la pantalla.
    static let brandText = Color(uiColor: brandTextColor)

    static let brandTextColor = UIColor { traits in
        traits.userInterfaceStyle == .dark ? opaque(0x8FD9C8) : opaque(0x15584C)
    }

    /// Código de un carácter señalado: mismo par en tema claro y oscuro.
    static let markColor = opaque(0xFFE08A)
    static let onMarkColor = opaque(0x3A2A00)

    /// El color opaco que se escribe `0xRRGGBB`.
    private static func opaque(_ rgb: Int) -> UIColor {
        func channel(_ shift: Int) -> CGFloat {
            CGFloat((rgb >> shift) & 0xFF) / 255
        }
        return UIColor(red: channel(16), green: channel(8), blue: channel(0), alpha: 1)
    }

    /// Ancho máximo de lectura en pantallas grandes.
    static let readableWidth: CGFloat = 640
    /// Alto mínimo de una acción: por encima del objetivo táctil recomendado.
    static let actionHeight: CGFloat = 52
    /// Alto mínimo de lo que se toca: el objetivo táctil recomendado.
    static let targetHeight: CGFloat = 44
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

/// Acción a todo el ancho, con un objetivo táctil amplio. Es un botón de
/// UIKit, como el campo de la referencia y el texto revelado: montada la
/// pantalla, es una pieza que se puede pulsar desde fuera, y así las pruebas
/// ejecutan la acción que cada vista le ha dado (decisión 0040).
struct ActionButton: View {
    let title: String
    var prominent = false
    /// Una acción que ahora no haría nada se ve apagada y así la dice el
    /// lector de pantalla.
    var enabled = true
    let action: () -> Void

    var body: some View {
        // SwiftUI es quien apaga y enciende el botón de UIKit.
        PressedButton(title: title, prominent: prominent, action: action).disabled(!enabled)
    }
}

/// El botón de UIKit de una acción.
private struct PressedButton: UIViewRepresentable {
    let title: String
    let prominent: Bool
    let action: () -> Void
    /// El tamaño de letra que la persona ha elegido en el sistema. Leerlo aquí
    /// hace que el botón se vuelva a pintar cuando cambia con la aplicación
    /// abierta.
    @Environment(\.dynamicTypeSize) private var textSize

    func makeCoordinator() -> Coordinator {
        Coordinator(action)
    }

    func makeUIView(context: Context) -> UIButton {
        let button = UIButton(configuration: prominent ? .borderedProminent() : .tinted())
        button.addTarget(context.coordinator, action: #selector(Coordinator.pressed), for: .primaryActionTriggered)
        button.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        return button
    }

    func updateUIView(_ button: UIButton, context: Context) {
        context.coordinator.action = action
        var look = prominent ? UIButton.Configuration.borderedProminent() : .tinted()
        look.title = title
        look.buttonSize = .large
        look.baseBackgroundColor = prominent ? Theme.brandColor : Theme.brandTextColor
        look.baseForegroundColor = prominent ? .white : Theme.brandTextColor
        let font = UIFont.preferredFont(
            forTextStyle: .headline,
            compatibleWith: UITraitCollection(preferredContentSizeCategory: UIContentSizeCategory(textSize)))
        look.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { attributes in
            var attributes = attributes
            attributes.font = font
            // Un título de varias líneas se centra línea a línea.
            let centered = NSMutableParagraphStyle()
            centered.alignment = .center
            attributes.paragraphStyle = centered
            return attributes
        }
        button.configuration = look
    }

    /// Todo el ancho que le dan y el alto de su título, que puede ocupar varias líneas.
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UIButton, context: Context) -> CGSize? {
        guard let width = proposal.measurableWidth else {
            return nil
        }
        let fitted = uiView.sizeThatFits(CGSize(width: width, height: .greatestFiniteMagnitude))
        return CGSize(width: width, height: max(fitted.height, Theme.actionHeight))
    }

    final class Coordinator: NSObject {
        var action: () -> Void

        init(_ action: @escaping () -> Void) {
            self.action = action
        }

        @objc func pressed() {
            action()
        }
    }
}

/// Texto de estado que cambia solo: quien no lo ve lo oye cuando aparece y
/// cuando cambia, una vez cada vez. `turn` distingue una respuesta nueva con el mismo texto que la
/// anterior (cotejar otra vez la misma referencia), que también se anuncia.
struct StatusText: View {
    let text: String?
    var turn: Int?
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
        let turn: Int?
    }
}

extension ProposedViewSize {
    /// El ancho que proponen a una pieza de UIKit, si con él puede medir su
    /// alto: uno concreto, finito y mayor que cero. SwiftUI también pregunta
    /// sin ancho, con ancho infinito y con cero; ahí la pieza da su tamaño propio.
    var measurableWidth: CGFloat? {
        guard let width, width.isFinite, width > 0 else {
            return nil
        }
        return width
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
