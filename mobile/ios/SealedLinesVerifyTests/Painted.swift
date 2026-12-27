import CoreGraphics
import Foundation
import Testing
import UIKit
import Vision

/// Una ventana pintada en una imagen: lo que la persona tiene delante, no lo
/// que dice el estado. SwiftUI no deja mirar un `Text` desde fuera (decisión
/// 0040), pero sí se puede leer lo que ha pintado: los píxeles, y el texto que
/// el lector de imágenes del sistema (Vision) encuentra en ellos.
@MainActor
struct Painted {
    /// Un color de la imagen, de 8 bits por canal.
    struct Pixel: Equatable, CustomStringConvertible {
        let red: UInt8
        let green: UInt8
        let blue: UInt8
        let alpha: UInt8

        /// El color tal como se ve en esa ventana sobre el fondo del sistema:
        /// uno translúcido (el secundario) se mezcla con él.
        @MainActor
        init(_ color: UIColor, in window: UIWindow) {
            func parts(_ color: UIColor) -> [CGFloat] {
                var red: CGFloat = 0
                var green: CGFloat = 0
                var blue: CGFloat = 0
                var alpha: CGFloat = 0
                color.resolvedColor(with: window.traitCollection)
                    .getRed(&red, green: &green, blue: &blue, alpha: &alpha)
                return [red, green, blue, alpha]
            }
            let over = parts(color)
            let under = parts(.systemBackground)
            let mixed = (0..<3).map { UInt8(((over[$0] * over[3] + under[$0] * (1 - over[3])) * 255).rounded()) }
            self.init(red: mixed[0], green: mixed[1], blue: mixed[2], alpha: 255)
        }

        init(red: UInt8, green: UInt8, blue: UInt8, alpha: UInt8) {
            self.red = red
            self.green = green
            self.blue = blue
            self.alpha = alpha
        }

        /// Lo que se parece a otro color: la mayor diferencia entre sus canales.
        func distance(to other: Pixel) -> Int {
            [(red, other.red), (green, other.green), (blue, other.blue), (alpha, other.alpha)]
                .map { abs(Int($0.0) - Int($0.1)) }
                .max() ?? 0
        }

        var description: String {
            "(\(red), \(green), \(blue), \(alpha))"
        }
    }

    /// Una línea de texto leída en la imagen, con el sitio que ocupa en la ventana.
    struct Line {
        let text: String
        let frame: CGRect
    }

    /// Píxeles por punto.
    private static let scale = 2
    private let image: CGImage
    private let bytes: [UInt8]
    private let width: Int
    private let height: Int
    /// La ventana, en puntos.
    let bounds: CGRect

    /// Pinta la ventana, con todo lo que tiene dentro, sobre un fondo
    /// transparente: lo que la ventana no cubre de forma opaca se queda sin
    /// opacidad en la imagen.
    init(_ window: UIWindow) throws {
        let width = Int(window.bounds.width) * Self.scale
        let height = Int(window.bounds.height) * Self.scale
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        let space = try #require(CGColorSpace(name: CGColorSpace.sRGB))
        let made: CGImage? = bytes.withUnsafeMutableBytes { buffer in
            guard
                let context = CGContext(
                    data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                    bytesPerRow: width * 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else {
                return nil
            }
            // El origen de UIKit está arriba; el de la imagen, abajo.
            context.translateBy(x: 0, y: CGFloat(height))
            context.scaleBy(x: CGFloat(Self.scale), y: -CGFloat(Self.scale))
            UIGraphicsPushContext(context)
            defer { UIGraphicsPopContext() }
            window.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
            return context.makeImage()
        }
        bounds = window.bounds
        self.width = width
        self.height = height
        image = try #require(made)
        self.bytes = bytes
    }

    /// El color pintado en ese punto de la ventana.
    func pixel(at point: CGPoint) -> Pixel {
        let column = min(max(Int(point.x * CGFloat(Self.scale)), 0), width - 1)
        let row = min(max(Int(point.y * CGFloat(Self.scale)), 0), height - 1)
        let start = (row * width + column) * 4
        return Pixel(red: bytes[start], green: bytes[start + 1], blue: bytes[start + 2], alpha: bytes[start + 3])
    }

    /// Los colores de una zona de la ventana, uno por píxel.
    func pixels(in zone: CGRect) -> [Pixel] {
        let zone = zone.intersection(bounds)
        guard !zone.isEmpty else {
            return []
        }
        let columns = Int(zone.minX * CGFloat(Self.scale))..<Int(zone.maxX * CGFloat(Self.scale))
        let rows = Int(zone.minY * CGFloat(Self.scale))..<Int(zone.maxY * CGFloat(Self.scale))
        return rows.flatMap { row in
            columns.map { column in
                let start = (row * width + column) * 4
                return Pixel(
                    red: bytes[start], green: bytes[start + 1], blue: bytes[start + 2], alpha: bytes[start + 3])
            }
        }
    }

    /// Parte de los píxeles de una zona que tienen ese color, de 0 a 1.
    func share(of colour: Pixel, in zone: CGRect, within tolerance: Int = 2) -> Double {
        let all = pixels(in: zone)
        return all.isEmpty ? 0 : Double(all.count { $0.distance(to: colour) <= tolerance }) / Double(all.count)
    }

    /// Lo pintado de oscuro en una zona, en puntos cuadrados. Cada píxel
    /// cuenta por lo oscuro que es, de 0 (blanco) a 1 (negro): un borde que
    /// cae a medio píxel cuenta por la mitad, y así una medida sale con más
    /// finura que un píxel. En una franja de un punto de alto es un largo.
    func darkness(in zone: CGRect) -> CGFloat {
        let dark = pixels(in: zone).reduce(0.0) { sum, pixel in
            sum + 1 - (Double(pixel.red) + Double(pixel.green) + Double(pixel.blue)) / (3 * 255)
        }
        return dark / CGFloat(Self.scale * Self.scale)
    }

    /// Las líneas de texto que se leen en la imagen, de arriba abajo.
    func lines() throws -> [Line] {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        request.recognitionLanguages = ["es-ES"]
        request.usesLanguageCorrection = false
        try VNImageRequestHandler(cgImage: image).perform([request])
        return (request.results ?? [])
            .compactMap { found -> Line? in
                guard let best = found.topCandidates(1).first else {
                    return nil
                }
                // Vision mide de 0 a 1 y desde abajo.
                let box = found.boundingBox
                return Line(
                    text: best.string,
                    frame: CGRect(
                        x: box.minX * bounds.width, y: (1 - box.maxY) * bounds.height,
                        width: box.width * bounds.width, height: box.height * bounds.height))
            }
            .sorted { ($0.frame.minY, $0.frame.minX) < ($1.frame.minY, $1.frame.minX) }
    }

    /// Letras cirílicas que se pintan igual que una latina. El lector de
    /// imágenes las da a veces por la latina aunque se le pida castellano:
    /// una «y» suelta al final de una línea la lee como «у» (U+0443) en unos
    /// modelos de iPhone y no en otros. Quien mira la pantalla lee lo mismo.
    private nonisolated static let lookalikes: [Character: Character] = [
        "а": "a", "в": "b", "е": "e", "к": "k", "м": "m", "н": "h", "о": "o", "р": "p", "с": "c", "т": "t",
        "у": "y", "х": "x", "і": "i", "ј": "j", "ѕ": "s",
    ]

    /// Lo que queda de un texto para compararlo con lo leído en una imagen:
    /// sus letras y cifras, sin acentos ni mayúsculas, y cada letra por la
    /// latina que se pinta igual. La puntuación y los espacios son lo que un
    /// lector de imágenes confunde.
    nonisolated static func letters(_ text: String) -> String {
        let plain = text.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "es"))
            .unicodeScalars.filter { CharacterSet.alphanumerics.contains($0) }.map(Character.init)
        return String(plain.map { lookalikes[$0] ?? $0 })
    }

    /// La imagen en PNG.
    func png() -> Data? {
        UIImage(cgImage: image).pngData()
    }
}

extension [Painted.Line] {
    /// Todo lo leído, seguido: un párrafo ocupa varias líneas.
    var letters: String {
        Painted.letters(map(\.text).joined())
    }

    /// Lo leído contiene ese texto.
    func show(_ text: String) -> Bool {
        letters.contains(Painted.letters(text))
    }

    /// La primera línea leída que contiene ese texto entero.
    func line(_ text: String) -> Painted.Line? {
        first { Painted.letters($0.text).contains(Painted.letters(text)) }
    }
}
