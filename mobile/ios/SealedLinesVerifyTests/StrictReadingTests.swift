import Foundation
import Testing

@testable import SealedLinesVerify

/// Lectura estricta del JSON del núcleo: lo que no se entiende entero es un
/// rechazo, nunca una entrega comprobada.
@Suite("Lectura estricta del núcleo")
struct StrictReadingTests {
    private static func verified(_ lines: String) -> String {
        "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":\(lines)}"
    }

    private static func revealed(_ segments: String) -> String {
        verified("[{\"position\":1,\"alias\":[{\"text\":\"A\"}],\"text\":\(segments)}]")
    }

    private func expectUnreadable(_ report: Report, _ json: String) {
        #expect(report.status == .rejected, "\(json)")
        #expect(report.code == BoundaryCode.unreadable, "\(json)")
        #expect(report.positions.isEmpty && report.receiptId.isEmpty, "\(json)")
    }

    // MARK: - Informe

    @Test func verifiedDeliveryKeepsItsReferenceAndEveryPosition() {
        let report = Report.parse(Fixtures.contract("verified.json"))

        #expect(report.status == .verified)
        #expect(report.receiptId == "456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ")
        #expect(report.positions.map(\.position) == [1, 2, 3])
        #expect(report.revealed == 1)
        #expect(report.hidden == 2)
        #expect(report.positions[0].content == nil)
        #expect(report.positions[2].content?.alias == [.text("B")])
        #expect(report.positions[2].content?.text == [.text("Si haces eso, no vuelvas mañana.")])
    }

    @Test func markedCharactersArriveAsTheirCodes() {
        let report = Report.parse(Fixtures.contract("verified-marked.json"))

        #expect(report.status == .verified)
        #expect(report.positions[1].content?.alias == [.text("B"), .code("U+200B")])
        #expect(report.positions[1].content?.text == [.text("abc"), .code("U+202E"), .text("dcba")])
    }

    @Test func rejectionCarriesOnlyTheCode() {
        let report = Report.parse(Fixtures.contract("rejected.json"))

        #expect(report.status == .rejected)
        #expect(report.code == "PROTO_FORMAT")
        #expect(report.positions.isEmpty && report.receiptId.isEmpty && report.kind.isEmpty)
    }

    @Test func unwritableProjectionIsAnInternalRejection() {
        #expect(Report.parse(Fixtures.contract("rejected-internal.json")).code == BoundaryCode.internal)
    }

    @Test(arguments: ["grant", "request"])
    func fileThatIsNotAnInitialDeliveryKeepsItsKind(kind: String) {
        let report = Report.parse(Fixtures.contract("unsupported-\(kind).json"))

        #expect(report.status == .unsupported)
        #expect(report.kind == kind)
    }

    @Test(arguments: [
        "", "nada", "[]", "7", "\"verified\"", "null", "{}", "{\"status\":\"otro\"}", "{\"status\":7}",
        "{\"status\":true}", "{\"status\":null}",
        "{\"status\":\"rejected\"}", "{\"status\":\"rejected\",\"code\":7}",
        "{\"status\":\"rejected\",\"code\":\"\"}", "{\"status\":\"rejected\",\"code\":null}",
        "{\"status\":\"rejected\",\"code\":\"PROTO_FORMAT\",\"otro\":1}",
        "{\"status\":\"unsupported\"}", "{\"status\":\"unsupported\",\"kind\":7}",
        "{\"status\":\"unsupported\",\"kind\":\"grant\",\"otro\":1}",
        "{\"status\":\"rejected\",\"code\":\"PROTO_FORMAT\"} sobra",
        "{'status':'rejected','code':'PROTO_FORMAT'}",
        "{\"status\":\"verified\"}", "{\"status\":\"verified\",\"receiptId\":\"r\"}",
        "{\"status\":\"verified\",\"lines\":[{\"position\":1}]}",
        "{\"status\":\"verified\",\"receiptId\":\"\",\"lines\":[{\"position\":1}]}",
        "{\"status\":\"verified\",\"receiptId\":7,\"lines\":[{\"position\":1}]}",
        "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":1}],\"aviso\":\"x\"}",
        "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":{\"position\":1}}",
        "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":1}],\"code\":\"PROTO_FORMAT\"}",
    ])
    func whatIsNotUnderstoodIsARejectionOfItsOwn(json: String) {
        expectUnreadable(Report.parse(json), json)
    }

    @Test func missingAnswerIsARejection() {
        #expect(Report.parse(nil).code == BoundaryCode.unreadable)
    }

    @Test(arguments: [
        "[]", "[7]", "[null]", "[[]]", "[\"1\"]", "[{}]", "[{\"position\":\"1\"}]", "[{\"position\":1.0}]",
        "[{\"position\":1.5}]", "[{\"position\":true}]", "[{\"position\":null}]", "[{\"position\":0}]",
        "[{\"position\":2}]", "[{\"position\":1},{\"position\":3}]", "[{\"position\":1},{\"position\":1}]",
        "[{\"position\":2},{\"position\":1}]", "[{\"position\":1,\"otro\":1}]",
        "[{\"position\":1,\"alias\":[{\"text\":\"A\"}]}]", "[{\"position\":1,\"text\":[{\"text\":\"A\"}]}]",
        "[{\"position\":1,\"alias\":\"A\",\"text\":\"hola\"}]",
        "[{\"position\":1,\"alias\":null,\"text\":null}]",
        "[{\"position\":4294967297}]", "[{\"position\":1e0}]",
    ])
    func verifiedReportWithAnUnreadablePositionIsRejected(lines: String) {
        let json = Self.verified(lines)
        expectUnreadable(Report.parse(json), json)
    }

    /// Cuántas posiciones están a la vista y cuántas siguen privadas.
    @Test func reportCountsWhatIsInSightAndWhatStaysPrivate() {
        let report = Report.parse(
            Self.verified(
                "[{\"position\":1,\"alias\":[],\"text\":[]},{\"position\":2},"
                    + "{\"position\":3,\"alias\":[],\"text\":[]},{\"position\":4},{\"position\":5}]"))

        #expect(report.status == .verified)
        #expect(report.revealed == 2 && report.hidden == 3)
        #expect(Report.rejected("PROTO_FORMAT").revealed == 0 && Report.rejected("PROTO_FORMAT").hidden == 0)
    }

    @Test func verifiedReportReadInFullIsStillVerified() {
        let report = Report.parse(Self.revealed("[]"))

        #expect(report.status == .verified)
        #expect(report.positions.first?.content?.text == [])
    }

    @Test(arguments: [
        "[7]", "[null]", "[\"hola\"]", "[{}]", "[{\"text\":\"\"}]", "[{\"text\":7}]", "[{\"code\":7}]",
        "[{\"text\":\"a\",\"code\":\"U+202E\"}]", "[{\"text\":\"a\",\"otro\":1}]", "[{\"code\":\"202E\"}]",
        "[{\"code\":\"U+202\"}]", "[{\"code\":\"U+202e\"}]", "[{\"code\":\"U+1234567\"}]", "[{\"code\":\"U+202E \"}]",
        "[{\"code\":\"\"}]", "[{\"code\":\"u+202E\"}]", "[{\"code\":\"U+２０２E\"}]",
        "[{\"code\":\"U+G02E\"}]", "[{\"code\":\"UA202E\"}]", "[{\"code\":\"U+202G\"}]", "[{\"code\":\"U+/02E\"}]",
        "[{\"code\":\"U+:02E\"}]",
        "[{\"code\":\"U+@02E\"}]",
        "[{\"text\":\"abc\\u202edcba\"}]", "[{\"text\":\"pa\\u200bgo\"}]", "[{\"text\":\"a\\u0000\"}]",
        "[{\"text\":\"a\\rb\"}]", "[{\"text\":\"\\ufeff\"}]", "[{\"text\":\"\\u2066x\\u2069\"}]",
        "[{\"text\":\"a\\u061cb\"}]", "[{\"text\":\"a\\u2028b\"}]", "[{\"text\":\"a\\u0085\"}]",
    ])
    func revealedTextWithAnUnreadableSegmentIsRejected(segments: String) {
        for json in [
            Self.revealed(segments), Self.verified("[{\"position\":1,\"alias\":\(segments),\"text\":[]}]"),
        ] {
            expectUnreadable(Report.parse(json), json)
        }
    }

    @Test(arguments: ["U+0000", "U+202E", "U+1F600", "U+10FFFF"])
    func codeOfFourToSixDigitsIsRead(code: String) {
        let report = Report.parse(Self.revealed("[{\"code\":\"\(code)\"}]"))

        #expect(report.positions.first?.content?.text == [.code(code)])
    }

    @Test func lineBreakAndTabAreTextNotMarks() {
        let report = Report.parse(Self.revealed("[{\"text\":\"uno\\n\\tdos\"}]"))

        #expect(report.positions.first?.content?.text == [.text("uno\n\tdos")])
    }

    // MARK: - Lectura con la cámara

    @Test func scanAnswersAreRead() {
        #expect(ScanEvent.parse(Fixtures.contract("scan-idle.json")) == .waiting)
        let partial = ScanEvent.parse(Fixtures.contract("scan-partial.json"))
        #expect(partial.status == .partial && partial.received <= partial.total && partial.total > 0)
        let notice = ScanEvent.parse(Fixtures.contract("scan-notice.json"))
        #expect(notice.status == .notice && !notice.code.isEmpty)
        let complete = ScanEvent.parse(Fixtures.contract("scan-complete.json"))
        #expect(complete.status == .complete && complete.report?.status == .verified)
    }

    /// Cada respuesta trae lo suyo y nada de las otras, con sus números.
    @Test func eachScanAnswerCarriesOnlyWhatIsItsOwn() {
        let waiting = ScanEvent.waiting
        #expect(waiting.status == .idle && waiting.received == 0 && waiting.total == 0)
        #expect(waiting.code.isEmpty && waiting.report == nil)

        let partial = ScanEvent.parse("{\"status\":\"partial\",\"received\":3,\"total\":8}")
        #expect(partial.status == .partial && partial.received == 3 && partial.total == 8)
        #expect(partial.code.isEmpty && partial.report == nil)

        let notice = ScanEvent.parse("{\"status\":\"notice\",\"code\":\"QR_FRAME\"}")
        #expect(notice.status == .notice && notice.code == "QR_FRAME")
        #expect(notice.received == 0 && notice.total == 0 && notice.report == nil)

        let complete = ScanEvent.complete(.rejected("PROTO_FORMAT"))
        #expect(complete.status == .complete && complete.report == .rejected("PROTO_FORMAT"))
        #expect(complete.received == 0 && complete.total == 0 && complete.code.isEmpty)
    }

    /// Los bordes del progreso: ninguna trama todavía y todas las tramas.
    @Test(arguments: [(0, 8), (8, 8), (0, 0)])
    func progressAtItsEdgesIsRead(received: Int, total: Int) {
        let event = ScanEvent.parse("{\"status\":\"partial\",\"received\":\(received),\"total\":\(total)}")

        #expect(event.status == .partial && event.received == received && event.total == total)
    }

    /// El mismo progreso o aviso es el que no cambia en nada de lo que se pinta.
    @Test func sameProgressIsTheOneThatDiffersInNothing() {
        func event(_ status: ScanEvent.Status, _ received: Int, _ total: Int, _ code: String) -> ScanEvent {
            ScanEvent(status: status, received: received, total: total, code: code, report: nil)
        }
        let seen = event(.partial, 3, 8, "A")

        #expect(seen.sameProgress(event(.partial, 3, 8, "A")))
        #expect(!seen.sameProgress(event(.notice, 3, 8, "A")))
        #expect(!seen.sameProgress(event(.partial, 4, 8, "A")))
        #expect(!seen.sameProgress(event(.partial, 3, 9, "A")))
        #expect(!seen.sameProgress(event(.partial, 3, 8, "B")))
    }

    @Test(arguments: [
        "", "{}", "{\"status\":\"otro\"}", "{\"status\":\"idle\",\"otro\":1}",
        "{\"status\":\"partial\"}", "{\"status\":\"partial\",\"received\":1}",
        "{\"status\":\"partial\",\"received\":\"1\",\"total\":8}",
        "{\"status\":\"partial\",\"received\":9,\"total\":8}",
        "{\"status\":\"partial\",\"received\":-1,\"total\":8}",
        "{\"status\":\"partial\",\"received\":1,\"total\":8,\"otro\":1}",
        "{\"status\":\"notice\"}", "{\"status\":\"notice\",\"code\":\"\"}",
        "{\"status\":\"notice\",\"code\":\"QR_FRAME\",\"otro\":1}",
        "{\"status\":\"complete\"}", "{\"status\":\"complete\",\"report\":\"verified\"}",
        "{\"status\":\"complete\",\"report\":{\"status\":\"verified\"}}",
        "{\"status\":\"complete\",\"report\":{\"status\":\"rejected\",\"code\":\"PROTO_FORMAT\"},\"otro\":1}",
    ])
    func scanAnswerThatIsNotUnderstoodEndsTheReadingWithARejection(json: String) {
        let event = ScanEvent.parse(json)

        #expect(event.status == .complete, "\(json)")
        #expect(event.report?.status == .rejected && event.report?.code == BoundaryCode.unreadable, "\(json)")
    }

    /// Lo que contesta la frontera del núcleo a una entrada que no admite.
    @Test func boundaryFailureEndsTheReadingWithTheRejectionOfTheCore() {
        let event = ScanEvent.parse(Fixtures.contract("rejected-internal.json"))

        #expect(event.status == .complete)
        #expect(event.report == .rejected(BoundaryCode.internal))
    }

    @Test func boundaryFailureOfAComparisonIsAFailureNeverAMatch() {
        let comparison = Comparison.parse(Fixtures.contract("rejected-internal.json"))

        #expect(comparison.status == .failed)
        #expect(comparison.code == BoundaryCode.internal)
        #expect(Texts.comparison(comparison) == .rejectMobileInternal)
    }

    @Test(arguments: [
        "{\"status\":\"rejected\",\"code\":\"PROTO_FORMAT\"}", "{\"status\":\"rejected\"}",
        "{\"status\":\"rejected\",\"code\":\"MOBILE_INTERNAL\",\"otro\":1}",
        "{\"status\":\"rejected\",\"code\":7}",
        "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":1}]}",
    ])
    func noOtherVerdictIsAnAnswerToAnImageOrAComparison(json: String) {
        #expect(ScanEvent.parse(json).report == .rejected(BoundaryCode.unreadable), "\(json)")
        #expect(Comparison.parse(json) == .failed(BoundaryCode.unreadable), "\(json)")
    }

    @Test func missingScanAnswerEndsTheReading() {
        #expect(ScanEvent.parse(nil).report?.code == BoundaryCode.unreadable)
    }

    // MARK: - Cotejo

    @Test func comparisonsAreRead() {
        #expect(Comparison.parse(Fixtures.contract("compared-matched.json")).status == .matched)
        let mismatch = Comparison.parse(Fixtures.contract("compared-mismatch.json"))
        #expect(mismatch.status == .mismatch && mismatch.code == "PROTO_COMPARE_MISMATCH")
        #expect(Comparison.parse(Fixtures.contract("compared-unavailable.json")).status == .unavailable)
    }

    @Test(arguments: [
        "", "{}", "true", "{\"status\":\"otro\"}", "{\"status\":\"matched\",\"otro\":1}",
        "{\"status\":\"matched\",\"code\":\"X\"}", "{\"status\":\"mismatch\"}",
        "{\"status\":\"mismatch\",\"code\":\"\"}", "{\"status\":\"mismatch\",\"code\":7}",
        "{\"status\":\"mismatch\",\"code\":\"PROTO_COMPARE_MISMATCH\",\"otro\":1}",
        "{\"status\":\"unavailable\",\"otro\":1}", "{\"status\":true}",
    ])
    func comparisonThatIsNotUnderstoodIsNeverAMatch(json: String) {
        let comparison = Comparison.parse(json)

        #expect(comparison.status == .failed, "\(json)")
        #expect(comparison.code == BoundaryCode.unreadable, "\(json)")
    }

    @Test func missingComparisonIsAFailure() {
        #expect(Comparison.parse(nil).status == .failed)
    }
}
