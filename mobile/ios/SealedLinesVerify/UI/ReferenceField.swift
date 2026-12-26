import SwiftUI
import UIKit

/// Campo donde la persona escribe la referencia que le dicta la fuente. No
/// corrige, no completa, no sugiere y no aprende de lo que se escribe: la
/// referencia tiene que llegar al núcleo tal como se tecleó.
struct ReferenceField: UIViewRepresentable {
    let text: String
    let label: String
    let typed: (String) -> Void
    /// «Hecho» en el teclado.
    let done: () -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(self)
    }

    func makeUIView(context: Context) -> UITextField {
        let field = UITextField()
        field.borderStyle = .roundedRect
        field.font = UIFontMetrics(forTextStyle: .body)
            .scaledFont(for: .monospacedSystemFont(ofSize: 16, weight: .regular))
        field.adjustsFontForContentSizeCategory = true
        field.autocorrectionType = .no
        field.autocapitalizationType = .none
        field.spellCheckingType = .no
        field.smartQuotesType = .no
        field.smartDashesType = .no
        field.smartInsertDeleteType = .no
        field.inlinePredictionType = .no
        field.keyboardType = .asciiCapable
        field.returnKeyType = .done
        field.clearButtonMode = .whileEditing
        if #available(iOS 18.0, *) {
            field.writingToolsBehavior = .none
        }
        field.delegate = context.coordinator
        field.addTarget(context.coordinator, action: #selector(Coordinator.changed(_:)), for: .editingChanged)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        field.setContentHuggingPriority(.required, for: .vertical)
        return field
    }

    func updateUIView(_ field: UITextField, context: Context) {
        context.coordinator.parent = self
        field.accessibilityLabel = label
        // Sin tocar el campo si ya trae la referencia del estado: el cursor no se mueve.
        if field.text != text {
            field.text = text
        }
    }

    /// Todo el ancho que le dan y, de alto, el de un objetivo táctil o el de
    /// su letra si es mayor: lo que se toca para escribir es el campo entero.
    func sizeThatFits(_ proposal: ProposedViewSize, uiView field: UITextField, context: Context) -> CGSize? {
        guard let width = proposal.measurableWidth else {
            return nil
        }
        return CGSize(width: width, height: max(field.intrinsicContentSize.height, Theme.targetHeight))
    }

    final class Coordinator: NSObject, UITextFieldDelegate {
        var parent: ReferenceField

        init(_ parent: ReferenceField) {
            self.parent = parent
        }

        @objc func changed(_ field: UITextField) {
            parent.typed(field.text ?? "")
        }

        func textFieldShouldReturn(_ field: UITextField) -> Bool {
            parent.done()
            field.resignFirstResponder()
            return true
        }
    }
}
