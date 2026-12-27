import Foundation
import SwiftUI
import Testing
import UIKit

@testable import SealedLinesVerify

/// Tras la decimotercera auditoría. El ancho con el que una pieza de UIKit puede medir
/// su alto. SwiftUI pregunta también sin ancho, con ancho infinito y con cero.
@Suite("Ancho que se propone a una pieza")
struct MeasurableWidthTests {
    @Test func onlyAConcreteFinitePositiveWidthCanBeMeasuredWith() {
        #expect(ProposedViewSize(width: 320, height: nil).measurableWidth == 320)
        #expect(ProposedViewSize(width: 0.5, height: 10).measurableWidth == 0.5)
        #expect(ProposedViewSize(width: nil, height: 10).measurableWidth == nil)
        #expect(ProposedViewSize.unspecified.measurableWidth == nil)
        #expect(ProposedViewSize.infinity.measurableWidth == nil)
        #expect(ProposedViewSize.zero.measurableWidth == nil)
        #expect(ProposedViewSize(width: -0.5, height: 10).measurableWidth == nil)
        #expect(ProposedViewSize(width: -.infinity, height: 10).measurableWidth == nil)
        #expect(ProposedViewSize(width: .nan, height: 10).measurableWidth == nil)
    }
}

/// Los textos de la aplicación sin ningún idioma que elegir: el inicio no
/// enseña el selector.
private struct WithoutLanguages: Catalogs {
    private let all = BundleCatalogs()

    var languages: [Language] {
        []
    }

    func catalog(_ language: Language?) -> Catalog {
        all.catalog(.spanish)
    }
}

extension MountedTests {
    /// Tras la decimotercera auditoría. Las medidas de las pantallas, que la mutación
    /// dejaba cambiar en un punto sin que fallara nada: separaciones,
    /// objetivos táctiles, márgenes y esquinas. Se miden en la ventana, con
    /// los textos de la aplicación en castellano y la letra de tamaño normal,
    /// sobre las piezas de UIKit (botones, campo, texto revelado, página) y
    /// sobre lo pintado.
    @MainActor
    @Suite("Medidas de las pantallas")
    struct MeasuresTests {
        private let mounted = Mounted(catalogs: BundleCatalogs())

        private var texts: Catalog {
            mounted.shell.catalog
        }

        private func window(
            _ mounted: Mounted, _ size: CGSize = CGSize(width: 390, height: 844),
            text: UIContentSizeCategory = .large
        ) throws -> UIWindow {
            mounted.shell.choose(.spanish)
            let window = UIWindow(windowScene: try Mounted.scene())
            window.frame = CGRect(origin: .zero, size: size)
            let root = UIHostingController(rootView: RootView(shell: mounted.shell, previews: { _ in nil }))
            root.traitOverrides.preferredContentSizeCategory = text
            root.overrideUserInterfaceStyle = .light
            window.rootViewController = root
            window.isHidden = false
            // `size` es el sitio que queda dentro de los márgenes del sistema.
            Mounted.fit(window, space: size)
            return window
        }

        /// Dónde está una pieza en su ventana.
        private func place(_ view: UIView) -> CGRect {
            view.convert(view.bounds, to: nil)
        }

        /// El alto que una vista pide para ese ancho.
        private func height(of view: some View, width: CGFloat = 350) -> CGFloat {
            UIHostingController(rootView: view)
                .sizeThatFits(in: CGSize(width: width, height: .greatestFiniteMagnitude)).height
        }

        /// Alto de la página montada, ya pintada con ese botón.
        private func page(_ window: UIWindow, with title: String) async throws -> CGFloat {
            try await Mounted.painted(window) { Mounted.button(title, in: window) != nil }
            try await Mounted.settled(window, rounds: 10)
            return try #require(Mounted.find(UIScrollView.self, in: window).map(\.contentSize.height).max())
        }

        /// Dos medidas iguales: la pantalla coloca en tercios de punto.
        private func same(_ measured: CGFloat, _ expected: CGFloat) -> Bool {
            abs(measured - expected) < 0.4
        }

        // MARK: - Inicio

        /// El selector de idioma añade al inicio su fila, con el alto de un
        /// objetivo táctil (44), separada de lo anterior como una sección
        /// (16 más los 12 que separan cada pieza de la página).
        @Test func languageRowIsATouchTargetSetApartLikeASection() async throws {
            let bare = Mounted(catalogs: WithoutLanguages())
            let with = try window(mounted)
            defer { with.isHidden = true }
            let without = try window(bare)
            defer { without.isHidden = true }
            try #require(!mounted.shell.languages.isEmpty && bare.shell.languages.isEmpty)
            let open = texts.text(.openFile)

            let added = try await page(with, with: open) - page(without, with: open)

            #expect(same(added, 12 + 16 + 44), "\(added)")
        }

        // MARK: - Veredicto

        private static let twoRevealed =
            "{\"status\":\"verified\",\"receiptId\":\"referencia-sintetica-para-pruebas\",\"lines\":"
            + "[{\"position\":1,\"alias\":[{\"text\":\"Fuente\"}],\"text\":[{\"text\":\"Primero.\"}]},"
            + "{\"position\":2,\"alias\":[{\"text\":\"Fuente\"}],\"text\":[{\"text\":\"Segundo.\"}]}]}"

        /// El campo de la referencia es un objetivo táctil: 44 puntos de alto.
        /// Cada posición lleva su rótulo a 6 de su texto y 6 de margen arriba
        /// y abajo, y una raya la separa de la siguiente; «Comprobar otra
        /// entrega» va 16 más abajo de lo que le tocaría.
        @Test func checkedDeliveryKeepsItsTouchTargetAndTheMeasuresOfItsPositions() async throws {
            let window = try window(mounted)
            defer { window.isHidden = true }
            mounted.stage.engine.file = Self.twoRevealed
            mounted.stage.openAndVerify()
            let again = texts.text(.again)
            try await Mounted.painted(window) {
                Mounted.find(SensitiveTextView.self, in: window).count == 2 && Mounted.button(again, in: window) != nil
            }
            try await Mounted.settled(window, rounds: 10)
            let field = try #require(Mounted.find(UITextField.self, in: window).first)
            let revealed = Mounted.find(SensitiveTextView.self, in: window).map(place).sorted { $0.minY < $1.minY }
            let button = place(try #require(Mounted.button(again, in: window)))
            let rule = height(of: Divider())
            let label = height(
                of: Text(texts.label(revealed: 2, alias: [.text("Fuente")]).attributed())
                    .font(.subheadline.weight(.semibold)))
            try #require(rule > 0 && rule < 1 && label > 10)

            #expect(field.frame.height == 44)
            // Todo el ancho de la página, menos sus márgenes de 20.
            #expect(field.frame.width == 350)
            try #require(window.bounds.inset(by: window.safeAreaInsets).width == 390)
            let between = revealed[1].minY - revealed[0].maxY
            #expect(same(between, 6 + 12 + rule + 12 + 6 + label + 6), "\(between), \(rule), \(label)")
            let below = button.minY - revealed[1].maxY
            #expect(same(below, 6 + 12 + rule + 12 + 16), "\(below)")
        }

        /// El texto revelado de la pantalla de verdad se puede seleccionar, no
        /// se puede editar y no convierte en enlaces lo que parezca un
        /// teléfono o una dirección: tocarlo abriría otra aplicación con parte
        /// del mensaje. Son valores de la plataforma por omisión, y aquí se
        /// leen en la vista montada.
        @Test func revealedTextOnTheScreenCanBeSelectedAndLinksNothing() async throws {
            let window = try window(mounted)
            defer { window.isHidden = true }
            mounted.stage.engine.file = Self.twoRevealed
            mounted.stage.openAndVerify()
            try await Mounted.painted(window) { Mounted.find(SensitiveTextView.self, in: window).count == 2 }

            for text in Mounted.find(SensitiveTextView.self, in: window) {
                #expect(text.isSelectable)
                #expect(text.dataDetectorTypes == [])
                #expect(!text.isEditable)
            }
        }

        /// El rótulo de una sección va 16 puntos más abajo que un título.
        @Test func sectionHeadingIsSetApartFromWhatComesBefore() {
            let plain = height(of: Text("Posiciones").font(.title3.bold()).frame(maxWidth: .infinity))

            #expect(same(height(of: Heading(text: "Posiciones", section: true)), plain + 16))
            #expect(same(height(of: Heading(text: "Posiciones")), height(of: Text("Posiciones").font(.title.bold()))))
        }

        // MARK: - Lectura

        /// La lectura ya pintada en una ventana de ese tamaño, con lo leído en ella.
        private func reading(
            _ size: CGSize, text: UIContentSizeCategory = .large
        ) async throws -> (window: UIWindow, image: Painted, lines: [Painted.Line]) {
            let window = try window(mounted, size, text: text)
            mounted.stage.presenter.scan()
            let cancel = texts.text(.scanCancel)
            try await Mounted.painted(window) { Mounted.button(cancel, in: window) != nil }
            try await Mounted.settled(window, rounds: 10)
            let image = try Painted(window)
            return (window, image, try image.lines())
        }

        /// Solo una pantalla más ancha que alta es apaisada: en una cuadrada
        /// el texto ocupa todo el ancho, como de pie.
        @Test(arguments: [0, 1])
        func onlyAScreenWiderThanTallPutsTheTextBesideTheImage(wider: CGFloat) async throws {
            // Lo que cuenta es el sitio que queda dentro de los márgenes del sistema.
            let size = CGSize(width: 600 + wider, height: 600)
            let (window, _, _) = try await reading(size)
            defer { window.isHidden = true }
            let space = window.bounds.inset(by: window.safeAreaInsets)
            try #require(space.width - space.height == wider, "\(space)")

            let cancel = place(try #require(Mounted.button(texts.text(.scanCancel), in: window)))

            #expect((cancel.width < space.width / 2) == (wider > 0))
        }

        /// Apaisada, la imagen ocupa lo que deja el texto, con 12 puntos de
        /// margen a cada lado y nada más entre los dos.
        @Test func wideReadingGivesTheImageAllTheTextLeavesWithItsMargin() async throws {
            let (window, image, _) = try await reading(CGSize(width: 844, height: 390))
            defer { window.isHidden = true }
            let space = window.bounds.inset(by: window.safeAreaInsets)
            let side = space.width - min(space.width * 0.45, Theme.readableWidth)

            // Una franja a media altura: lo oscuro en ella es el ancho de la imagen.
            let across = image.darkness(in: CGRect(x: space.minX, y: space.midY, width: side, height: 1))
            let half = image.darkness(in: CGRect(x: space.minX, y: space.midY, width: side / 2, height: 1))

            #expect(abs(across - (side - 24)) < 0.3, "\(across) de \(side)")
            #expect(abs(half - (side / 2 - 12)) < 0.3, "\(half)")
        }

        /// Lo que la esquina redondeada le quita al cuarto de arriba a la
        /// izquierda de un rectángulo negro. El cuarto acaba en un punto de
        /// dentro del rectángulo, y lo que mide de ancho y de alto se lee en
        /// dos franjas de un punto que acaban en ese mismo punto: así no
        /// depende de en qué tercio de punto cae cada borde.
        private func cut(of image: Painted, from corner: CGPoint, to inside: CGPoint) -> CGFloat {
            let quarter = CGRect(x: corner.x, y: corner.y, width: inside.x - corner.x, height: inside.y - corner.y)
            let across = image.darkness(in: CGRect(x: corner.x, y: inside.y - 1, width: quarter.width, height: 1))
            let down = image.darkness(in: CGRect(x: inside.x - 1, y: corner.y, width: 1, height: quarter.height))
            return across * down - image.darkness(in: quarter)
        }

        /// Lo que quita la esquina de un rectángulo redondeado con ese radio.
        private func cut(radius: CGFloat) throws -> CGFloat {
            let window = UIWindow(windowScene: try Mounted.scene())
            window.frame = CGRect(x: 0, y: 0, width: 200, height: 120)
            let shape = Color.black.clipShape(RoundedRectangle(cornerRadius: radius)).padding(10).ignoresSafeArea()
            let root = UIHostingController(rootView: shape)
            root.overrideUserInterfaceStyle = .light
            window.rootViewController = root
            window.isHidden = false
            defer { window.isHidden = true }
            window.layoutIfNeeded()
            return cut(of: try Painted(window), from: .zero, to: CGPoint(x: 100, y: 60))
        }

        /// Las esquinas de la imagen de la cámara van redondeadas con radio
        /// 12. El control: con 11 o con 13 la esquina quita otra cosa.
        @Test func imageOfTheCameraHasItsCornersRoundedByTwelve() async throws {
            let (window, image, _) = try await reading(CGSize(width: 844, height: 390))
            defer { window.isHidden = true }
            let space = window.bounds.inset(by: window.safeAreaInsets)
            let width = space.width - min(space.width * 0.45, Theme.readableWidth) - 24
            let inside = CGPoint(x: space.minX + 12 + (width / 2).rounded(), y: space.midY.rounded())

            let missing = cut(of: image, from: CGPoint(x: space.minX, y: space.minY), to: inside)

            let twelve = try cut(radius: 12)
            #expect(abs(missing - twelve) < 1.2, "\(missing) y \(twelve)")
            #expect(abs(try cut(radius: 11) - twelve) > 3)
            #expect(abs(try cut(radius: 13) - twelve) > 3)
        }

        /// Con la letra de accesibilidad mayor las instrucciones llenan la
        /// pantalla. La imagen de la cámara, que es con lo que se apunta a los
        /// códigos, se ve entera sin desplazar nada: de pie va arriba, fija,
        /// con el texto debajo; apaisada, a un lado.
        @Test(arguments: [CGSize(width: 390, height: 844), CGSize(width: 844, height: 390)])
        func withTheLargestTextTheImageOfTheCameraIsInSightWithoutScrolling(size: CGSize) async throws {
            let (window, image, lines) = try await reading(size, text: .accessibilityExtraExtraExtraLarge)
            defer { window.isHidden = true }
            let space = window.bounds.inset(by: window.safeAreaInsets)
            let black = Painted.Pixel(red: 0, green: 0, blue: 0, alpha: 255)

            #expect(image.share(of: black, in: window.bounds) > 0.2)
            // Lo primero que se lee es el título de la lectura, nunca otra cosa.
            let title = try #require(lines.first, "No se lee nada")
            let heading = Painted.letters(texts.text(.scanTitle))
            #expect(heading.hasPrefix(Painted.letters(title.text)) && !title.text.isEmpty, "\(lines.map(\.text))")
            if size.width < size.height {
                // Arriba, el 45 % del alto, con la proporción de la imagen de pie.
                let high = space.height * 0.45
                let top = CGRect(x: space.minX, y: space.minY, width: space.width, height: high)
                try #require(high * 9 / 16 <= space.width)
                #expect(image.darkness(in: top) > high * high * 9 / 16 * 0.97)
                #expect(title.frame.minY >= top.maxY - 2, "\(title.text) en \(title.frame)")
            }
        }

        /// Con la letra normal, de pie, las instrucciones van antes que la imagen.
        @Test func withNormalTextTheInstructionsComeBeforeTheImage() async throws {
            let (window, image, lines) = try await reading(CGSize(width: 390, height: 844))
            defer { window.isHidden = true }
            let space = window.bounds.inset(by: window.safeAreaInsets)

            let title = try #require(lines.line(texts.text(.scanTitle)), "\(lines.map(\.text))")
            // Una franja de un punto de ancho por el centro, de arriba abajo: la
            // imagen la llena de negro sin interrupción; las letras del título
            // la cruzan a trozos.
            let above = CGRect(x: space.midX, y: space.minY, width: 1, height: title.frame.maxY - space.minY)
            let below = CGRect(x: space.midX, y: title.frame.maxY, width: 1, height: space.maxY - title.frame.maxY)

            #expect(image.darkness(in: below) > 150)
            #expect(image.darkness(in: above) < image.darkness(in: below) / 4)
        }
    }
}
