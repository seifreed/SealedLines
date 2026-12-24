import SwiftUI
import UIKit

extension Shown {
    /// El texto con sus códigos resaltados, para un rótulo de SwiftUI.
    func attributed() -> AttributedString {
        var result = AttributedString()
        let source = painted as NSString
        var place = 0
        for mark in marks {
            result += AttributedString(
                source.substring(with: NSRange(location: place, length: mark.lowerBound - place)))
            var code = AttributedString(source.substring(with: NSRange(location: mark.lowerBound, length: mark.count)))
            code.backgroundColor = Color(uiColor: Theme.markColor)
            code.foregroundColor = Color(uiColor: Theme.onMarkColor)
            code.font = .subheadline.monospaced()
            result += code
            place = mark.upperBound
        }
        result += AttributedString(source.substring(from: place))
        return result
    }

    /// El texto con sus códigos resaltados, para una vista de texto de UIKit.
    /// La dirección de cada párrafo la decide su propio texto.
    func attributedText() -> NSAttributedString {
        let paragraph = NSMutableParagraphStyle()
        paragraph.baseWritingDirection = .natural
        paragraph.alignment = .natural
        let result = NSMutableAttributedString(
            string: painted,
            attributes: [
                .font: UIFont.preferredFont(forTextStyle: .body),
                .foregroundColor: UIColor.label,
                .paragraphStyle: paragraph,
            ])
        let code = UIFontMetrics(forTextStyle: .body)
            .scaledFont(for: .monospacedSystemFont(ofSize: 16, weight: .regular))
        for mark in marks {
            result.addAttributes(
                [.backgroundColor: Theme.markColor, .foregroundColor: Theme.onMarkColor, .font: code],
                range: NSRange(location: mark.lowerBound, length: mark.count))
        }
        return result
    }
}

/// Texto revelado de un recibo, seleccionable. Quien no lo ve oye cada código
/// nombrado como carácter invisible, no unas letras sueltas.
struct SensitiveText: UIViewRepresentable {
    let shown: Shown
    /// Recibe lo que la persona copia.
    let copy: (String) -> Void

    func makeUIView(context: Context) -> SensitiveTextView {
        SensitiveTextView(copy: copy)
    }

    func updateUIView(_ view: SensitiveTextView, context: Context) {
        view.copied = copy
        view.show(shown)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: SensitiveTextView, context: Context) -> CGSize? {
        guard let width = proposal.width, width.isFinite, width > 0 else {
            return nil
        }
        let fitted = uiView.sizeThatFits(CGSize(width: width, height: .greatestFiniteMagnitude))
        return CGSize(width: width, height: fitted.height)
    }
}

/// Vista de texto que solo deja seleccionar y copiar. Lo que se copia no lo
/// escribe la vista en ningún portapapeles: se lo entrega a `copied`, que es
/// quien sabe dejarlo solo en este dispositivo. Nunca lleva un carácter
/// señalado: en la vista solo está su código.
///
/// El menú de selección no ofrece «Buscar», «Traducir», «Compartir» ni las
/// herramientas de escritura: llevarían el mensaje a otros servicios. Tampoco
/// se puede arrastrar el texto a otra aplicación.
final class SensitiveTextView: UITextView {
    private var shown: Shown?
    /// Recibe lo que la persona copia, sin los aislantes que solo sirven para pintar.
    var copied: (String) -> Void

    init(copy: @escaping (String) -> Void) {
        copied = copy
        super.init(frame: .zero, textContainer: nil)
        isEditable = false
        isSelectable = true
        isScrollEnabled = false
        backgroundColor = .clear
        textContainerInset = .zero
        textContainer.lineFragmentPadding = 0
        adjustsFontForContentSizeCategory = true
        dataDetectorTypes = []
        textDragInteraction?.isEnabled = false
        if #available(iOS 18.0, *) {
            writingToolsBehavior = .none
        }
        setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        nil
    }

    func show(_ next: Shown) {
        guard next != shown else {
            return
        }
        shown = next
        attributedText = next.attributedText()
        accessibilityValue = next.marks.isEmpty ? nil : next.spoken
    }

    /// Lo seleccionado, sin los aislantes que solo sirven para pintar.
    private var selection: String {
        guard let range = selectedTextRange, let selected = text(in: range) else {
            return ""
        }
        return Shown.copied(selected)
    }

    override func copy(_ sender: Any?) {
        let selected = selection
        guard !selected.isEmpty else {
            return
        }
        copied(selected)
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        switch action {
        case #selector(copy(_:)):
            !selection.isEmpty
        case #selector(select(_:)), #selector(selectAll(_:)):
            super.canPerformAction(action, withSender: sender)
        default:
            false
        }
    }

    /// Del menú que propone el sistema solo queda el grupo de edición, que
    /// aquí se reduce a «Copiar» y «Seleccionar todo».
    override func editMenu(for textRange: UITextRange, suggestedActions: [UIMenuElement]) -> UIMenu? {
        UIMenu(children: suggestedActions.filter { ($0 as? UIMenu)?.identifier == .standardEdit })
    }
}
