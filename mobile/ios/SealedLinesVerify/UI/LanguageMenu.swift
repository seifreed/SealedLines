import SwiftUI
import UIKit

/// Selector de idioma: el botón desplegable del sistema, que al tocarlo enseña
/// su menú con el idioma elegido marcado. Es un botón de UIKit, como las
/// acciones (decisión 0040): lo que recibe el toque es el botón entero, y
/// mide por lo menos un objetivo táctil de alto y de ancho. Su título es el
/// idioma elegido; quien no lo ve oye de qué es el selector y qué hay elegido.
struct LanguageMenu: UIViewRepresentable {
    /// Una opción del menú: un idioma, o el del sistema con `nil`.
    struct Option: Equatable {
        let title: String
        let language: Language?
    }

    /// De qué es el selector, para el lector de pantalla.
    let label: String
    let options: [Option]
    let chosen: Language?
    let choose: (Language?) -> Void
    /// El tamaño de letra que la persona ha elegido en el sistema. Leerlo aquí
    /// hace que el botón se vuelva a pintar cuando cambia con la aplicación
    /// abierta.
    @Environment(\.dynamicTypeSize) private var textSize

    func makeUIView(context: Context) -> UIButton {
        let button = UIButton(configuration: .plain())
        button.showsMenuAsPrimaryAction = true
        button.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        return button
    }

    func updateUIView(_ button: UIButton, context: Context) {
        let current = options.first { $0.language == chosen }?.title
        var look = UIButton.Configuration.plain()
        look.title = current
        look.baseForegroundColor = Theme.brandTextColor
        // Las dos flechas del desplegable del sistema, detrás del título.
        look.image = UIImage(systemName: "chevron.up.chevron.down")
        look.imagePlacement = .trailing
        look.imagePadding = 4
        look.preferredSymbolConfigurationForImage = UIImage.SymbolConfiguration(scale: .small)
        let font = UIFont.preferredFont(
            forTextStyle: .body,
            compatibleWith: UITraitCollection(preferredContentSizeCategory: UIContentSizeCategory(textSize)))
        look.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { attributes in
            var attributes = attributes
            attributes.font = font
            return attributes
        }
        button.configuration = look
        button.menu = UIMenu(
            children: options.map { option in
                UIAction(title: option.title, state: option.language == chosen ? .on : .off) { [choose] _ in
                    choose(option.language)
                }
            })
        button.accessibilityLabel = label
        button.accessibilityValue = current
    }

    /// El ancho de su título, sin pasar del que le dan, y el alto que ese
    /// título necesita; ni de ancho ni de alto menos que un objetivo táctil.
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UIButton, context: Context) -> CGSize? {
        let most = proposal.measurableWidth ?? .greatestFiniteMagnitude
        let fitted = uiView.sizeThatFits(CGSize(width: most, height: .greatestFiniteMagnitude))
        return CGSize(
            width: max(min(fitted.width, most), Theme.targetHeight), height: max(fitted.height, Theme.targetHeight))
    }
}
