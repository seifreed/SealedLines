import Foundation
import SwiftUI
import Testing
import UIKit

@testable import SealedLinesVerify

extension MountedTests {
    /// Decimotercera auditoría, B1. Lo que las pantallas pintan con SwiftUI no
    /// tiene pieza de UIKit que mirar: aquí se pinta la ventana en una imagen y
    /// se afirma lo que se lee en ella y de qué color es. Los textos son los de
    /// la aplicación, en castellano, y no los del catálogo de prueba: lo que
    /// se lee es lo que leería una persona.
    @MainActor
    @Suite("Lo que se ve pintado")
    struct PaintedTests {
        private let mounted = Mounted(catalogs: BundleCatalogs())
        private let heard = ScreensTests.Heard()

        private var texts: Catalog {
            mounted.shell.catalog
        }

        /// La pantalla en una ventana de la escena: solo una así se pinta en
        /// una imagen. `size` es el sitio que le queda para pintar dentro de
        /// los márgenes del sistema, igual en cualquier iPhone.
        private func window(_ size: CGSize = CGSize(width: 390, height: 844)) throws -> UIWindow {
            mounted.shell.choose(.spanish)
            let window = UIWindow(windowScene: try Mounted.scene())
            window.frame = CGRect(origin: .zero, size: size)
            defer { Mounted.fit(window, space: size) }
            let root = RootView(shell: mounted.shell, previews: { _ in nil })
                .environment(\.announce) { [heard] text, language in
                    heard.said.append(text)
                    heard.languages.append(language)
                }
            window.rootViewController = UIHostingController(rootView: root)
            window.isHidden = false
            return window
        }

        /// Pinta la ventana y lee su texto, dejando a SwiftUI las vueltas que
        /// necesite hasta que se lea lo esperado. Devuelve lo último leído, se
        /// haya cumplido o no: lo afirma quien llama.
        private func read(
            _ window: UIWindow, until done: ([Painted.Line]) -> Bool
        ) async throws -> (image: Painted, lines: [Painted.Line]) {
            var last: (image: Painted, lines: [Painted.Line])?
            for _ in 0..<20 {
                try await Mounted.settled(window, rounds: 5)
                let image = try Painted(window)
                let lines = try image.lines()
                last = (image, lines)
                if done(lines) {
                    break
                }
            }
            return try #require(last)
        }

        // MARK: - Veredicto

        /// Lo que se espera ver de un informe del núcleo.
        struct Seen: Sendable, CustomTestStringConvertible {
            let file: String
            let title: TextKey
            let explanation: TextKey
            /// El código del rechazo, que se enseña tal cual.
            let code: String?

            var testDescription: String {
                file
            }

            static let all = [
                Seen(file: "verified.json", title: .verifiedTitle, explanation: .verifiedBody, code: nil),
                Seen(
                    file: "unsupported-grant.json", title: .unsupportedTitle, explanation: .unsupportedGrant,
                    code: nil),
                Seen(
                    file: "rejected.json", title: .rejectedTitle, explanation: .rejectProtoFormat,
                    code: "PROTO_FORMAT"),
            ]

            /// Color del icono que acompaña al título.
            @MainActor var tint: UIColor {
                switch title {
                case .verifiedTitle: Theme.brandTextColor
                case .rejectedTitle: .systemRed
                default: .secondaryLabel
                }
            }
        }

        /// El veredicto se ve: su título, distinto en cada caso, su
        /// explicación, su icono con su color y, si es un rechazo, su código.
        /// Borrar cualquiera de ellos de la vista deja el estado igual y esta
        /// imagen distinta.
        @Test(arguments: Seen.all)
        func verdictIsPaintedWithItsTitleItsExplanationItsIconAndItsCode(seen: Seen) async throws {
            let window = try window()
            defer { window.isHidden = true }
            mounted.stage.engine.file = Fixtures.contract(seen.file)
            mounted.stage.openAndVerify()
            let again = texts.text(.again)

            let (image, lines) = try await read(window) { $0.show(again) && $0.show(texts.text(seen.explanation)) }

            #expect(lines.show(texts.text(seen.title)), "\(lines.map(\.text))")
            #expect(lines.show(texts.text(seen.explanation)))
            for other in Seen.all where other.title != seen.title {
                #expect(!lines.show(texts.text(other.title)))
                #expect(!lines.show(texts.text(other.explanation)))
            }
            let rejection = texts.text(.errorCode, "")
            if let code = seen.code {
                #expect(lines.show(texts.text(.errorCode, code)))
            } else {
                #expect(!lines.show(rejection))
            }

            // El icono va delante del título, por encima de la explicación: en esa
            // esquina lo pintado es suyo y de su color.
            let first = try #require(Painted.letters(texts.text(seen.explanation)).prefix(12).nilIfEmpty)
            let below = try #require(lines.first { Painted.letters($0.text).hasPrefix(first) })
            let corner = CGRect(x: 0, y: 0, width: 58, height: below.frame.minY - 4)
            let background = Painted.Pixel(.systemBackground, in: window)
            let marks = image.pixels(in: corner).filter { $0.distance(to: background) > 40 }
            let tinted = marks.count { $0.distance(to: Painted.Pixel(seen.tint, in: window)) <= 40 }
            #expect(marks.count > 400)
            #expect(Double(tinted) > Double(marks.count) * 0.6)
        }

        /// Una entrega comprobada enseña además la referencia del recibo, cómo
        /// cotejarla y sus posiciones, con el rótulo de cada una.
        @Test func checkedDeliveryIsPaintedWithItsReferenceAndItsPositions() async throws {
            let window = try window()
            defer { window.isHidden = true }
            mounted.stage.engine.file =
                "{\"status\":\"verified\",\"receiptId\":\"referencia-sintetica-para-pruebas\",\"lines\":"
                + "[{\"position\":1},{\"position\":2,\"alias\":[{\"text\":\"Fuente\"}],"
                + "\"text\":[{\"text\":\"Texto de ejemplo.\"}]}]}"
            mounted.stage.openAndVerify()
            let revealed = texts.label(revealed: 2, alias: [.text("Fuente")]).painted

            let (_, lines) = try await read(window) { $0.show(revealed) }

            #expect(lines.show(texts.text(.referenceTitle)), "\(lines.map(\.text))")
            #expect(lines.show("referencia-sintetica-para-pruebas"))
            #expect(lines.show(texts.text(.referenceHelp)), "\(lines.map(\.text))")
            #expect(lines.show(texts.text(.referenceLabel)))
            #expect(lines.show(texts.text(.linesTitle)))
            #expect(lines.show("1 mensaje a la vista y 1 posición privada."))
            #expect(lines.show("Posición 1 · Mensaje privado"))
            #expect(lines.show("Posición 2 · Fuente"))
            #expect(lines.show(revealed))
            #expect(lines.show("Texto de ejemplo."))
        }

        // MARK: - Inicio

        @Test func homeIsPaintedWithWhatTheCheckProvesAndTheChosenLanguage() async throws {
            let window = try window()
            defer { window.isHidden = true }

            let (_, lines) = try await read(window) { $0.show(Language.spanish.ownName) }

            for key in [TextKey.homeTitle, .homeIntro, .disclaimerTitle, .disclaimer, .scope, .languageLabel] {
                #expect(lines.show(texts.text(key)), "\(key)")
            }
            #expect(lines.show(Language.spanish.ownName))
            #expect(lines.show("No es un certificado de autenticidad de WhatsApp"))
        }

        /// Visto en las capturas de la decimotercera auditoría: con la letra de
        /// accesibilidad mayor, el nombre del idioma elegido se partía letra a
        /// letra junto a su rótulo. Ahora va debajo, entero; con la letra
        /// normal, los dos siguen en la misma línea.
        @Test(arguments: [UIContentSizeCategory.large, .accessibilityExtraExtraExtraLarge])
        func chosenLanguageIsReadWholeBesideItsLabelOrBelowIt(size: UIContentSizeCategory) async throws {
            let window = try window()
            defer { window.isHidden = true }
            window.rootViewController?.traitOverrides.preferredContentSizeCategory = size
            let label = texts.text(.languageLabel)
            let chosen = Language.spanish.ownName

            let (_, lines) = try await read(window) { lines in
                // El selector va al final de la página.
                for scroll in Mounted.find(UIScrollView.self, in: window) {
                    let end = scroll.contentSize.height - scroll.bounds.height + scroll.adjustedContentInset.bottom
                    scroll.contentOffset.y = max(end, -scroll.adjustedContentInset.top)
                }
                return lines.line(label) != nil && lines.line(chosen) != nil
            }

            let name = try #require(lines.line(chosen), "\(lines.map(\.text))")
            let title = try #require(lines.line(label))
            if size.isAccessibilityCategory {
                #expect(name.frame.minY >= title.frame.maxY - 4)
                #expect(abs(name.frame.minX - title.frame.minX) < 30)
            } else {
                #expect(abs(name.frame.midY - title.frame.midY) < 8)
                #expect(name.frame.minX > title.frame.maxX)
            }
        }

        // MARK: - Lectura

        /// De pie y apaisada: la lectura dice qué hacer y cuenta su progreso,
        /// que además se anuncia a quien no lo ve, una vez cada vez que cambia.
        @Test(arguments: [CGSize(width: 390, height: 844), CGSize(width: 844, height: 390)])
        func progressOfTheReadingIsPaintedAndAnnounced(size: CGSize) async throws {
            let window = try window(size)
            defer { window.isHidden = true }
            mounted.shell.foreground(true)
            let waiting = texts.text(.scanWaiting)
            let progress = "Tramas recibidas: 1 de 8"
            try #require(waiting == "Buscando códigos…")

            mounted.shell.scan()
            let (_, before) = try await read(window) { $0.show(waiting) }

            #expect(before.show(texts.text(.scanTitle)), "\(before.map(\.text))")
            #expect(before.show(texts.text(.scanHint)), "\(before.map(\.text))")
            #expect(before.show(waiting))
            #expect(heard.said == [waiting])

            mounted.stage.frame(mounted.shell.state.ticket)
            let (_, after) = try await read(window) { $0.show(progress) }

            #expect(after.show(progress), "\(after.map(\.text))")
            #expect(!after.show(waiting))
            #expect(heard.said == [waiting, progress])

            // La misma trama otra vez no se vuelve a anunciar.
            mounted.stage.frame(mounted.shell.state.ticket)
            try await Mounted.settled(window, rounds: 20)
            #expect(heard.said == [waiting, progress])
            #expect(heard.languages.allSatisfy { $0 == "es" })
        }

        /// Sin cámara todavía, su sitio en la pantalla es un rectángulo negro.
        @Test func placeOfTheCameraIsBlackWhileThereIsNoCamera() async throws {
            let window = try window()
            defer { window.isHidden = true }
            let before = try Painted(window)
            let black = Painted.Pixel(red: 0, green: 0, blue: 0, alpha: 255)
            #expect(before.share(of: black, in: window.bounds) < 0.05)

            mounted.stage.presenter.scan()
            let (image, _) = try await read(window) { $0.show(texts.text(.scanCancel)) }

            #expect(mounted.shell.camera == nil && mounted.shell.state.screen == .scan)
            #expect(image.share(of: black, in: window.bounds) > 0.2)
        }

        // MARK: - Tapa de privacidad

        /// La tapa es opaca y del color de la marca de lado a lado, y lo único
        /// que se lee en ella es el nombre de la aplicación. El control: con
        /// este mismo método, en la ventana que tapa se lee el veredicto.
        @Test func coverIsPaintedOpaqueInTheColourOfTheBrandWithOnlyTheNameOfTheApplication() async throws {
            mounted.shell.choose(.spanish)
            let scene = try Mounted.scene()
            let delegate = mounted.delegate()
            delegate.connect(scene, delivered: [])
            defer { delegate.sceneDidDisconnect(scene) }
            delegate.sceneDidBecomeActive(scene)
            mounted.stage.openAndVerify()
            let window = try #require(delegate.window)
            let title = texts.text(.verifiedTitle)
            let (_, under) = try await read(window) { $0.show(title) }
            try #require(under.show(title))

            delegate.sceneWillResignActive(scene)
            let cover = try #require(delegate.cover)
            let (image, lines) = try await read(cover) { !$0.isEmpty }

            let brand = Painted.Pixel(Theme.brandColor, in: cover)
            let edge = cover.bounds.insetBy(dx: 1, dy: 1)
            for corner in [
                CGPoint(x: edge.minX, y: edge.minY), CGPoint(x: edge.maxX, y: edge.minY),
                CGPoint(x: edge.minX, y: edge.maxY), CGPoint(x: edge.maxX, y: edge.maxY),
            ] {
                #expect(image.pixel(at: corner) == brand, "\(corner)")
            }
            #expect(image.pixels(in: cover.bounds).allSatisfy { $0.alpha == 255 })
            #expect(image.share(of: brand, in: cover.bounds) > 0.97)
            #expect(lines.map { Painted.letters($0.text) } == [Painted.letters("SealedLines Verify")])
            #expect(!lines.show(title))
        }
    }
}

extension Substring {
    /// `nil` si no tiene nada.
    fileprivate var nilIfEmpty: String? {
        isEmpty ? nil : String(self)
    }
}
