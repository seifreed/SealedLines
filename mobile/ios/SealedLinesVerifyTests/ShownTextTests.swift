import Foundation
import Testing

@testable import SealedLinesVerify

/// `contracts/shown-text.json`: el texto revelado tal como debe enseñarlo
/// cualquier verificador.
@Suite("Texto revelado por segmentos")
struct ShownTextTests {
    private struct Case: Sendable, CustomTestStringConvertible {
        let name: String
        let text: String
        let segments: String

        var testDescription: String { name }
    }

    private static func contract() -> [String: Any] {
        let data = (try? Fixtures.data("shown-text.json")) ?? Data()
        return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
    }

    /// Los casos del contrato, con sus trozos todavía como JSON del núcleo.
    private static let cases: [Case] = (contract()["cases"] as? [[String: Any]] ?? []).compactMap { item in
        guard let name = item["name"] as? String, let text = item["text"] as? String,
            let segments = item["segments"],
            let json = try? JSONSerialization.data(withJSONObject: segments)
        else {
            return nil
        }
        return Case(name: name, text: text, segments: String(decoding: json, as: UTF8.self))
    }

    private static func segments(_ item: Case) throws -> [Segment] {
        let array = try JSONSerialization.jsonObject(with: Data(item.segments.utf8))
        return try Segment.read(try #require(array as? [Any]))
    }

    /// Cómo parte el núcleo un texto, escrito aquí con la regla de esta aplicación.
    private static func split(_ text: String) -> [Segment] {
        var segments: [Segment] = []
        var visible = ""
        for scalar in text.unicodeScalars {
            if Segment.mustBeMarked(scalar) {
                if !visible.isEmpty {
                    segments.append(.text(visible))
                    visible = ""
                }
                let digits = String(scalar.value, radix: 16, uppercase: true)
                segments.append(.code("U+" + String(repeating: "0", count: max(0, 4 - digits.count)) + digits))
            } else {
                visible.unicodeScalars.append(scalar)
            }
        }
        return visible.isEmpty ? segments : segments + [.text(visible)]
    }

    @Test func contractIsNotEmpty() {
        #expect(Self.cases.count >= 14)
        // Las pruebas por caso que solo miran los textos con algún carácter
        // señalado tienen con qué: sin ninguno pasarían sin comprobar nada.
        #expect(Self.cases.count { $0.text.unicodeScalars.contains(where: Segment.mustBeMarked) } >= 5)
    }

    @Test(arguments: cases)
    private func segmentsOfTheContractAreReadAsTheCoreWritesThem(item: Case) throws {
        #expect(try Self.segments(item) == Self.split(item.text))
    }

    @Test(arguments: cases)
    private func shownTextNeverCarriesAMarkedCharacter(item: Case) throws {
        let segments = try Self.segments(item)
        let shown = Shown.of(segments) { "carácter invisible \($0)" }

        #expect(!shown.text.unicodeScalars.contains(where: Segment.mustBeMarked))
        #expect(!shown.spoken.unicodeScalars.contains(where: Segment.mustBeMarked))
        // Copiar todo lo pintado da lo que se lee: sin aislantes y sin el carácter.
        #expect(Shown.copied(shown.painted) == shown.text)
        #expect(shown.marks.count == segments.count { if case .code = $0 { true } else { false } })
    }

    @Test(arguments: cases)
    private func textWithAMarkedCharacterLeftInsideIsNotUnderstood(item: Case) throws {
        guard item.text.unicodeScalars.contains(where: Segment.mustBeMarked) else {
            return
        }
        let whole = try JSONSerialization.data(withJSONObject: [["text": item.text]])
        let array = try #require(try JSONSerialization.jsonObject(with: whole) as? [Any])

        #expect(throws: Unreadable.self) {
            try Segment.read(array)
        }
    }

    /// El conjunto señalado es exactamente el del contrato, carácter a carácter.
    @Test func markedSetIsTheOneOfTheContract() throws {
        let ranges = try #require(Self.contract()["marked"] as? [String])
        var marked = Set<UInt32>()
        for range in ranges {
            let ends = range.split(separator: "-").compactMap { UInt32($0.dropFirst(2), radix: 16) }
            let first = try #require(ends.first)
            marked.formUnion(first...(ends.count > 1 ? ends[1] : first))
        }
        let unmarked = try #require((Self.contract()["unmarked"] as? [String: Any])?["codes"] as? [String])
        for code in unmarked {
            let value = try #require(UInt32(code.dropFirst(2), radix: 16))
            #expect(!marked.contains(value), "\(code)")
            #expect(!Segment.mustBeMarked(try #require(Unicode.Scalar(value))), "\(code)")
        }
        for value in UInt32(0)...0x10FFFF {
            guard let scalar = Unicode.Scalar(value) else {
                continue
            }
            if Segment.mustBeMarked(scalar) != marked.contains(value) {
                Issue.record("U+\(String(value, radix: 16, uppercase: true)) no coincide con el contrato")
            }
        }
    }

    // MARK: - Lo que se pinta

    @Test func codeIsWrittenInBracketsAndIsolatedFromTheDirectionOfTheText() {
        let shown = Shown.of([.text("abc"), .code("U+202E"), .text("dcba")]) { "invisible \($0)" }

        #expect(shown.text == "abc[U+202E]dcba")
        #expect(shown.spoken == "abcinvisible U+202Edcba")
        #expect(shown.painted == "abc\u{2066}[U+202E]\u{2069}dcba")
        #expect(shown.marks == [4..<12])
        #expect((shown.painted as NSString).substring(with: NSRange(location: 4, length: 8)) == "[U+202E]")
    }

    @Test func marksAreMeasuredInTheUnitsTheTextViewUses() {
        let shown = Shown.of([.text("ok 👍"), .code("U+202E"), .code("U+200B")]) { $0 }

        #expect(
            shown.marks.map { (shown.painted as NSString).substring(with: NSRange($0)) } == ["[U+202E]", "[U+200B]"])
    }

    @Test func textInsideALabelKeepsItsMarksInPlace() {
        let alias = Shown.of([.text("B"), .code("U+200B")]) { "invisible \($0)" }

        let label = alias.within(before: "Posición 2 · ", after: " ·")

        #expect(label.text == "Posición 2 · B[U+200B] ·")
        #expect(label.spoken == "Posición 2 · Binvisible U+200B ·")
        #expect(label.marks.map { (label.painted as NSString).substring(with: NSRange($0)) } == ["[U+200B]"])
    }

    @Test func copyingPartOfThePaintedTextNeverCopiesAnIsolate() {
        let shown = Shown.of([.text("a"), .code("U+2066"), .text("b")]) { $0 }
        let half = String(shown.painted.prefix(4))

        #expect(half == "a\u{2066}[U")
        #expect(Shown.copied(half) == "a[U")
    }

    @Test func emptyTextPaintsNothing() {
        let shown = Shown.of([]) { $0 }

        #expect(shown.text.isEmpty && shown.painted.isEmpty && shown.marks.isEmpty)
    }
}

extension NSRange {
    fileprivate init(_ range: Range<Int>) {
        self.init(location: range.lowerBound, length: range.count)
    }
}
