import Foundation
import SwiftUI
import Testing
import UIKit
import UniformTypeIdentifiers
import os

@testable import SealedLinesVerify

/// Las piezas de UIKit, ejecutadas de verdad en el simulador.
@MainActor
@Suite("Vistas de la plataforma", .serialized)
struct PlatformTests {
    private let shown = Shown.of([.text("abc"), .code("U+202E"), .text("dcba")]) { "carácter invisible \($0)" }

    private let copied = Copied()

    /// Lo que la vista entrega para copiar.
    @MainActor
    final class Copied {
        var texts: [String] = []
    }

    private func view() -> SensitiveTextView {
        let view = SensitiveTextView(copy: { [copied] in copied.texts.append($0) })
        view.show(shown)
        return view
    }

    @Test func revealedTextIsPaintedWithItsCodesHighlightedAndIsolated() throws {
        let view = view()
        let painted = try #require(view.attributedText)

        #expect(painted.string == "abc\u{2066}[U+202E]\u{2069}dcba")
        #expect(!Shown.copied(painted.string).unicodeScalars.contains(where: Segment.mustBeMarked))
        #expect(painted.attribute(.backgroundColor, at: 4, effectiveRange: nil) as? UIColor == Theme.markColor)
        #expect(painted.attribute(.backgroundColor, at: 0, effectiveRange: nil) == nil)
        #expect(painted.attribute(.backgroundColor, at: 12, effectiveRange: nil) == nil)
        #expect(view.accessibilityValue == "abccarácter invisible U+202Edcba")
    }

    /// El rótulo de una posición (SwiftUI) resalta sus códigos donde caen,
    /// también detrás de un carácter que ocupa dos unidades UTF-16.
    @Test func labelOfAPositionHighlightsEachCodeWhereItFalls() {
        let label = Shown.of([.text("ok 👍"), .code("U+202E"), .text("x"), .code("U+200B")]) { $0 }

        let painted = label.attributed()

        #expect(String(painted.characters) == label.painted)
        let marked = painted.runs.filter { $0.swiftUI.backgroundColor != nil }
        #expect(marked.map { String(painted[$0.range].characters) } == ["[U+202E]", "[U+200B]"])
        #expect(marked.allSatisfy { $0.swiftUI.foregroundColor != nil && $0.swiftUI.font != nil })
        let plain = Shown.of([.text("Posición 3 · B")]) { $0 }.attributed()
        #expect(String(plain.characters) == "Posición 3 · B")
        #expect(plain.runs.allSatisfy { $0.swiftUI.backgroundColor == nil })
    }

    @Test func textWithoutMarksIsPaintedAsItIs() {
        let view = SensitiveTextView(copy: { _ in })
        view.show(Shown.of([.text("Hola")]) { $0 })

        #expect(view.attributedText.string == "Hola")
    }

    @Test func itCannotBeEditedDraggedNorSentAnywhere() {
        let view = view()

        #expect(!view.isEditable && view.isSelectable && !view.isScrollEnabled)
        #expect(view.dataDetectorTypes.isEmpty)
        if #available(iOS 18.0, *) {
            #expect(view.writingToolsBehavior == .none)
        }
        #expect(view.textDragInteraction?.isEnabled != true)
        view.selectAll(nil)
        #expect(view.canPerformAction(#selector(UIResponderStandardEditActions.copy(_:)), withSender: nil))
        for action in [
            #selector(UIResponderStandardEditActions.paste(_:)), #selector(UIResponderStandardEditActions.cut(_:)),
            #selector(UIResponderStandardEditActions.delete(_:)), Selector(("_share:")), Selector(("_define:")),
            Selector(("_translate:")), Selector(("_lookup:")), Selector(("_searchWeb:")),
        ] {
            #expect(!view.canPerformAction(action, withSender: nil), "\(action)")
        }
    }

    /// El menú de selección: del que propone el sistema solo queda el grupo de
    /// edición. «Buscar», «Traducir», «Compartir» y las sugerencias llevarían
    /// el mensaje a otros servicios.
    @Test func selectionMenuKeepsOnlyTheEditGroup() throws {
        let view = view()
        view.selectAll(nil)
        let range = try #require(view.selectedTextRange)
        let copy = UICommand(title: "Copiar", action: #selector(UIResponderStandardEditActions.copy(_:)))
        let suggested: [UIMenuElement] = [
            UIMenu(identifier: .standardEdit, options: .displayInline, children: [copy]),
            UIMenu(identifier: .lookup, options: .displayInline, children: [UIAction(title: "Buscar") { _ in }]),
            UIMenu(identifier: .share, options: .displayInline, children: [UIAction(title: "Compartir") { _ in }]),
            UIMenu(identifier: .replace, options: .displayInline, children: [UIAction(title: "Reemplazar") { _ in }]),
            UIMenu(
                identifier: .autoFill, options: .displayInline, children: [UIAction(title: "Autorrelleno") { _ in }]),
            UIAction(title: "Suelta") { _ in },
            UICommand(title: "Traducir", action: Selector(("_translate:"))),
        ]

        let menu = try #require(view.editMenu(for: range, suggestedActions: suggested))

        #expect(menu.children.count == 1)
        #expect((menu.children.first as? UIMenu)?.identifier == .standardEdit)
        #expect((menu.children.first as? UIMenu)?.children.map(\.title) == ["Copiar"])
    }

    @Test func selectionMenuWithNoEditGroupOffersNothing() throws {
        let view = view()
        view.selectAll(nil)
        let range = try #require(view.selectedTextRange)

        let menu = view.editMenu(for: range, suggestedActions: [UIAction(title: "Compartir") { _ in }])

        #expect(menu?.children.isEmpty == true)
    }

    @Test func nothingIsCopiedWithoutASelection() {
        let view = view()
        view.selectedRange = NSRange(location: 2, length: 0)

        #expect(!view.canPerformAction(#selector(UIResponderStandardEditActions.copy(_:)), withSender: nil))
        view.copy(nil)

        #expect(copied.texts.isEmpty)
    }

    /// Lo copiado es lo que se lee: con el código, sin aislantes y sin el
    /// carácter. La vista no lo escribe en ningún portapapeles: lo entrega a
    /// quien sabe dejarlo solo en este dispositivo.
    @Test func copyingHandsOverWhatIsReadAndWritesNoPasteboardItself() {
        let view = view()
        let written = UIPasteboard.general.changeCount
        view.selectAll(nil)

        view.copy(nil)

        #expect(copied.texts == ["abc[U+202E]dcba"])
        view.selectedRange = NSRange(location: 2, length: 5)
        view.copy(nil)
        // La selección cruza un aislante, que no se copia.
        #expect(copied.texts == ["abc[U+202E]dcba", "c[U+"])
        #expect(UIPasteboard.general.changeCount == written)
    }

    // MARK: - Portapapeles

    /// Lo que se le pide a un portapapeles.
    @MainActor
    final class Written {
        var calls: [(items: [[String: Any]], options: [UIPasteboard.OptionsKey: Any])] = []
    }

    /// La invariante: lo copiado no sale de este dispositivo. Sin
    /// `localOnly`, el portapapeles universal lo llevaría a los demás equipos
    /// de la persona.
    @Test func copiedTextIsOnePlainTextItemThatStaysOnThisDevice() throws {
        let written = Written()

        LocalClipboard(put: { written.calls.append(($0, $1)) }).copy("abc[U+202E]dcba")

        #expect(written.calls.count == 1)
        let call = try #require(written.calls.first)
        #expect(call.items.count == 1)
        #expect(call.items.first?.count == 1)
        #expect(call.items.first?[UTType.utf8PlainText.identifier] as? String == "abc[U+202E]dcba")
        #expect(call.options[.localOnly] as? Bool == true)
        // Sin caducidad ni ninguna otra opción: solo la que lo deja aquí.
        #expect(Array(call.options.keys) == [.localOnly])
    }

    @Test func byDefaultItWritesToTheGeneralPasteboardOfTheSystem() {
        UIPasteboard.general.items = []
        defer { UIPasteboard.general.items = [] }

        LocalClipboard().copy("texto sintético")

        #expect(UIPasteboard.general.numberOfItems == 1)
        #expect(UIPasteboard.general.string == "texto sintético")
    }

    /// La vista no pone márgenes ni fondo propios, su letra sigue al tamaño
    /// elegido y cede el ancho antes que desbordar la página.
    @Test func itIsPaintedWithoutMarginsOfItsOwnAndFollowsTheChosenTextSize() throws {
        let view = view()
        let painted = try #require(view.attributedText)

        #expect(view.backgroundColor == .clear)
        #expect(view.textContainerInset == .zero && view.textContainer.lineFragmentPadding == 0)
        #expect(view.adjustsFontForContentSizeCategory)
        #expect(view.contentCompressionResistancePriority(for: .horizontal) == .defaultLow)
        #expect(painted.attribute(.font, at: 0, effectiveRange: nil) as? UIFont == .preferredFont(forTextStyle: .body))
        #expect(
            painted.attribute(.font, at: 4, effectiveRange: nil) as? UIFont
                == UIFontMetrics(forTextStyle: .body)
                .scaledFont(for: .monospacedSystemFont(ofSize: 16, weight: .regular)))
        // Sin estilo de párrafo: la dirección y la alineación son las del propio texto.
        #expect(painted.attribute(.paragraphStyle, at: 0, effectiveRange: nil) == nil)
        #expect(NSParagraphStyle.default.baseWritingDirection == .natural)
        #expect(NSParagraphStyle.default.alignment == .natural)
    }

    /// Veces que se ha escrito en el texto de una vista.
    final class Edits: NSObject, NSTextStorageDelegate, Sendable {
        private let made = OSAllocatedUnfairLock(initialState: 0)

        var count: Int {
            made.withLock { $0 }
        }

        func textStorage(
            _ textStorage: NSTextStorage, didProcessEditing editedMask: NSTextStorage.EditActions,
            range editedRange: NSRange, changeInLength delta: Int
        ) {
            made.withLock { $0 += 1 }
        }
    }

    /// Decimotercera auditoría, menor 5. Pintar otra vez el mismo texto no lo
    /// escribe de nuevo: escribirlo deshace lo que la persona tiene
    /// seleccionado. El control: otro texto sí se escribe, y una vez.
    @Test func paintingTheSameTextAgainDoesNotWriteItAgain() {
        let view = view()
        let edits = Edits()
        view.textStorage.delegate = edits
        view.selectedRange = NSRange(location: 1, length: 2)

        view.show(shown)
        #expect(edits.count == 0)
        #expect(view.selectedRange == NSRange(location: 1, length: 2))

        let other = Shown.of([.text("otro")]) { $0 }
        view.show(other)
        let written = edits.count
        #expect(written > 0)
        #expect(view.attributedText.string == "otro")

        view.show(other)
        #expect(edits.count == written)
    }

    @Test func heightFollowsTheTextAtTheGivenWidth() {
        let view = SensitiveTextView(copy: { _ in })
        view.show(Shown.of([.text(String(repeating: "palabra ", count: 60))]) { $0 })

        let narrow = view.sizeThatFits(CGSize(width: 200, height: CGFloat.greatestFiniteMagnitude)).height
        let wide = view.sizeThatFits(CGSize(width: 600, height: CGFloat.greatestFiniteMagnitude)).height

        #expect(narrow > wide && wide > 20)
    }

    // MARK: - Campo de la referencia

    @Test func referenceFieldNeitherCorrectsNorLearnsNorSuggests() throws {
        let typed = Typed()
        let host = UIHostingController(
            rootView: ReferenceField(text: "abc", label: "Referencia", typed: { typed.values.append($0) }, done: {}))
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 320, height: 200))
        window.rootViewController = host
        window.isHidden = false
        host.view.layoutIfNeeded()
        let field = try #require(Self.find(UITextField.self, in: host.view))

        #expect(field.text == "abc")
        #expect(field.accessibilityLabel == "Referencia")
        #expect(field.autocorrectionType == .no && field.spellCheckingType == .no)
        #expect(field.autocapitalizationType == .none)
        #expect(field.smartQuotesType == .no && field.smartDashesType == .no && field.smartInsertDeleteType == .no)
        #expect(field.inlinePredictionType == .no)
        #expect(field.textContentType == nil)
        #expect(!field.isSecureTextEntry)
        #expect(field.keyboardType == .asciiCapable && field.returnKeyType == .done)
        #expect(field.borderStyle == .roundedRect && field.clearButtonMode == .whileEditing)
        #expect(
            field.font
                == UIFontMetrics(forTextStyle: .body)
                .scaledFont(for: .monospacedSystemFont(ofSize: 16, weight: .regular)))
        #expect(field.adjustsFontForContentSizeCategory)
        #expect(field.contentCompressionResistancePriority(for: .horizontal) == .defaultLow)
        #expect(field.contentHuggingPriority(for: .vertical) == .required)
        if #available(iOS 18.0, *) {
            #expect(field.writingToolsBehavior == .none)
        }
        field.text = "abcd"
        field.sendActions(for: .editingChanged)
        #expect(typed.values == ["abcd"])
        window.isHidden = true
    }

    @MainActor
    final class Typed {
        var values: [String] = []
    }

    private static func find<Wanted: UIView>(_ kind: Wanted.Type, in view: UIView) -> Wanted? {
        (view as? Wanted) ?? view.subviews.lazy.compactMap { find(kind, in: $0) }.first
    }

    // MARK: - Colores

    /// Los tres componentes de un color en un tema, de 0 a 255.
    private static func rgb(_ color: UIColor, _ style: UIUserInterfaceStyle) -> [Int] {
        var red: CGFloat = 0
        var green: CGFloat = 0
        var blue: CGFloat = 0
        var alpha: CGFloat = 0
        color.resolvedColor(with: UITraitCollection(userInterfaceStyle: style))
            .getRed(&red, green: &green, blue: &blue, alpha: &alpha)
        #expect(alpha == 1)
        return [red, green, blue].map { Int(($0 * 255).rounded()) }
    }

    /// Contraste entre dos colores según WCAG 2.
    private static func contrast(_ one: [Int], _ other: [Int]) -> Double {
        func luminance(_ color: [Int]) -> Double {
            let linear = color.map { Double($0) / 255 }.map {
                $0 <= 0.039_28 ? $0 / 12.92 : pow(($0 + 0.055) / 1.055, 2.4)
            }
            return 0.212_6 * linear[0] + 0.715_2 * linear[1] + 0.072_2 * linear[2]
        }
        let (dark, light) = (min(luminance(one), luminance(other)), max(luminance(one), luminance(other)))
        return (light + 0.05) / (dark + 0.05)
    }

    /// Los colores propios son los decididos, en claro y en oscuro, y el texto
    /// que va sobre cada uno se lee: contraste de 4,5 o más.
    @Test func ownColoursAreTheDecidedOnesAndTheirTextCanBeRead() {
        let white = [255, 255, 255]
        let black = [0, 0, 0]

        #expect(Self.rgb(Theme.brandColor, .light) == [0x15, 0x58, 0x4C])
        #expect(Self.rgb(Theme.brandColor, .dark) == [0x1F, 0x7A, 0x6A])
        #expect(Self.rgb(Theme.brandTextColor, .light) == [0x15, 0x58, 0x4C])
        #expect(Self.rgb(Theme.brandTextColor, .dark) == [0x8F, 0xD9, 0xC8])
        for style in [UIUserInterfaceStyle.light, .dark] {
            #expect(Self.rgb(Theme.markColor, style) == [0xFF, 0xE0, 0x8A])
            #expect(Self.rgb(Theme.onMarkColor, style) == [0x3A, 0x2A, 0x00])
            #expect(Self.contrast(white, Self.rgb(Theme.brandColor, style)) >= 4.5)
            #expect(Self.contrast(Self.rgb(Theme.onMarkColor, style), Self.rgb(Theme.markColor, style)) >= 4.5)
        }
        #expect(Self.contrast(Self.rgb(Theme.brandTextColor, .light), white) >= 4.5)
        #expect(Self.contrast(Self.rgb(Theme.brandTextColor, .dark), black) >= 4.5)
        #expect(Theme.readableWidth == 640)
    }

    // MARK: - Teclados y cámara

    @Test func onlyTheSystemKeyboardIsAllowed() {
        let delegate = AppDelegate()

        #expect(!delegate.application(.shared, shouldAllowExtensionPointIdentifier: .keyboard))
        // Y solo eso: lo demás que la aplicación pueda alojar no se toca.
        #expect(
            delegate.application(
                .shared, shouldAllowExtensionPointIdentifier: UIApplication.ExtensionPointIdentifier(rawValue: "otro")))
    }

    @Test func nothingIsSavedForRestoration() throws {
        let delegate = AppDelegate()
        let coder = NSKeyedArchiver(requiringSecureCoding: true)

        #expect(!delegate.application(.shared, shouldSaveSecureApplicationState: coder))
        #expect(!delegate.application(.shared, shouldRestoreSecureApplicationState: coder))
        coder.finishEncoding()
        let scene = try #require(UIApplication.shared.connectedScenes.first)
        #expect(SceneDelegate().stateRestorationActivity(for: scene) == nil)
    }

    #if targetEnvironment(simulator)
        /// El simulador no tiene cámara, y la cámara por omisión de una lectura
        /// es la del dispositivo: no hay imagen que enseñar. Lo que la lectura
        /// dice entonces se prueba en `CameraPiecesTests`.
        @Test func readingOfADeviceWithoutACameraHasNoPreview() {
            let camera = DeviceCamera(
                pixelLimit: 1_000_000, coreQueue: AppServices.shared.coreQueue,
                listener: CameraListener(frame: { _, _, _ in }, unavailable: {}))

            #expect(DeviceCamera.back() == nil)
            #expect(camera.makePreview() == nil)
        }
    #endif
}
