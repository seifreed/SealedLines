import Foundation
import SwiftUI
import Testing
import UIKit

@testable import SealedLinesVerify

/// Las piezas de UIKit, ejecutadas de verdad en el simulador.
@MainActor
@Suite("Vistas de la plataforma", .serialized)
struct PlatformTests {
    private let shown = Shown.of([.text("abc"), .code("U+202E"), .text("dcba")]) { "carácter invisible \($0)" }

    private func view() -> SensitiveTextView {
        let view = SensitiveTextView()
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

    @Test func textWithoutMarksIsPaintedAsItIs() {
        let view = SensitiveTextView()
        view.show(Shown.of([.text("Hola")]) { $0 })

        #expect(view.attributedText.string == "Hola")
    }

    @Test func itCannotBeEditedDraggedNorSentAnywhere() {
        let view = view()

        #expect(!view.isEditable && view.isSelectable && !view.isScrollEnabled)
        #expect(view.dataDetectorTypes.isEmpty)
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
    }

    /// Lo copiado es lo que se lee: con el código, sin aislantes y sin el carácter.
    @Test func copyingGivesTheCodeAndStaysOnThisDevice() throws {
        let view = view()
        UIPasteboard.general.items = []
        view.selectAll(nil)

        view.copy(nil)

        #expect(UIPasteboard.general.string == "abc[U+202E]dcba")
        view.selectedRange = NSRange(location: 2, length: 5)
        view.copy(nil)
        // La selección cruza un aislante, que no se copia.
        #expect(UIPasteboard.general.string == "c[U+")
        UIPasteboard.general.items = []
    }

    @Test func heightFollowsTheTextAtTheGivenWidth() {
        let view = SensitiveTextView()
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

    // MARK: - Teclados y cámara

    @Test func onlyTheSystemKeyboardIsAllowed() {
        let delegate = AppDelegate()

        #expect(!delegate.application(.shared, shouldAllowExtensionPointIdentifier: .keyboard))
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
        /// El simulador no tiene cámara: la lectura lo dice una sola vez y no falla.
        @Test func deviceWithoutACameraSaysSoOnce() async throws {
            let failures = Failures()
            let camera = DeviceCamera(
                pixelLimit: 1_000_000, coreQueue: AppServices.shared.coreQueue,
                listener: CameraListener(
                    frame: { _, _, _ in failures.count += 100 }, unavailable: { failures.count += 1 }))

            #expect(camera.makePreview() == nil)
            camera.start()
            camera.start()
            camera.stop()
            camera.stop()
            try await Task.sleep(for: .milliseconds(200))

            #expect(failures.count == 1)
        }
    #endif

    final class Failures: @unchecked Sendable {
        var count = 0
    }
}
