import Foundation
import Testing

@testable import SealedLinesVerify

/// Lo que las pantallas dicen de cada estado, decidido fuera de ellas.
@Suite("Qué dice la pantalla del veredicto")
struct VerdictTests {
    private let verified = Report.parse(Fixtures.contract("verified.json"))

    @Test func checkedDeliveryIsTitledAsCheckedAndShowsItsReceipt() {
        let verdict = Verdict(verified)

        #expect(verified.status == .verified)
        #expect(verdict.title == .verifiedTitle)
        #expect(verdict.explanation == .verifiedBody)
        #expect(verdict.code == nil)
        #expect(verdict.showsReceipt)
        #expect(verdict.symbol == "checkmark.seal.fill")
    }

    @Test func rejectionIsTitledAsRejectedWithItsReasonAndItsCodeAndShowsNoReceipt() {
        let verdict = Verdict(.rejected("PROTO_SIGNATURE"))

        #expect(verdict.title == .rejectedTitle)
        #expect(verdict.explanation == .rejectProtoSignature)
        #expect(verdict.code == Phrase(.errorCode, "PROTO_SIGNATURE"))
        #expect(!verdict.showsReceipt)
        #expect(verdict.symbol == "xmark.octagon.fill")
    }

    @Test func unknownRejectionKeepsItsCodeInSight() {
        let verdict = Verdict(.rejected("PROTO_NUEVO"))

        #expect(verdict.title == .rejectedTitle)
        #expect(verdict.explanation == .rejectUnknown)
        #expect(verdict.code == Phrase(.errorCode, "PROTO_NUEVO"))
    }

    @Test(arguments: [
        ("grant", TextKey.unsupportedGrant), ("request", .unsupportedRequest), ("otro", .unsupportedOther),
    ])
    func fileThatIsNotAnInitialDeliveryIsNeitherCheckedNorRejected(kind: String, explanation: TextKey) {
        let verdict = Verdict(Report(status: .unsupported, receiptId: "", positions: [], code: "", kind: kind))

        #expect(verdict.title == .unsupportedTitle)
        #expect(verdict.explanation == explanation)
        #expect(verdict.code == nil)
        #expect(!verdict.showsReceipt)
        #expect(verdict.symbol == "questionmark.folder.fill")
    }

    @Test func theThreeVerdictsNeverShareTitleNorSymbol() {
        let verdicts = [
            Verdict(verified), Verdict(.rejected("PROTO_FORMAT")),
            Verdict(Report.parse(Fixtures.contract("unsupported-grant.json"))),
        ]

        #expect(Set(verdicts.map(\.title)).count == 3)
        #expect(Set(verdicts.map(\.symbol)).count == 3)
        #expect(verdicts.filter(\.showsReceipt).count == 1)
    }
}

@Suite("Qué dice la pantalla de lectura")
struct ScanStatusTests {
    @Test func beforeAnyCodeItSaysItIsWaiting() {
        #expect(Texts.scan(.waiting) == Phrase(.scanWaiting))
    }

    @Test func partialTransferSaysHowManyFramesOfHowMany() {
        let progress = ScanEvent.parse(Fixtures.contract("scan-partial.json"))

        #expect(progress.status == .partial)
        #expect(
            Texts.scan(progress) == Phrase(.scanProgress, String(progress.received), String(progress.total)))
        #expect(progress.received != progress.total)
    }

    @Test func noticeSaysItsOwnText() {
        let notice = ScanEvent.parse("{\"status\":\"notice\",\"code\":\"QR_FOREIGN\"}")

        #expect(Texts.scan(notice) == Phrase(.noticeQrForeign))
        #expect(Texts.scan(ScanEvent.parse("{\"status\":\"notice\",\"code\":\"QR_NUEVO\"}")) == Phrase(.noticeUnknown))
    }

    @Test func completeTransferSaysNothingOfItsOwn() {
        #expect(Texts.scan(.complete(.rejected("PROTO_FORMAT"))) == Phrase(.scanWaiting))
    }

    @Test func phraseIsWrittenWithItsValuesInTheLanguage() {
        let texts = catalog([.scanProgress: "Tramas: %1$d de %2$d", .scanWaiting: "Buscando"])

        #expect(texts.text(Phrase(.scanProgress, "3", "8")) == "Tramas: 3 de 8")
        #expect(texts.text(Phrase(.scanWaiting)) == "Buscando")
    }
}

@Suite("Rótulos de las posiciones")
struct LineLabelTests {
    private let marked: [TextKey: String] = [.markedCharacter: "invisible %1$s"]

    private func texts(_ revealed: String) -> Catalog {
        catalog(marked.merging([.lineRevealed: revealed, .linePrivate: "Posición %1$d · privada"]) { $1 })
    }

    @Test func aliasGoesWhereTheTranslationPutsIt() {
        let label = texts("Posición %1$d · %2$s").label(revealed: 3, alias: [.text("B")])

        #expect(label.text == "Posición 3 · B")
        #expect(label.painted == label.text && label.spoken == label.text)
        #expect(label.marks.isEmpty)
    }

    @Test func aliasMayComeFirstOrInTheMiddle() {
        #expect(
            texts("%2$s (posición %1$d)").label(revealed: 12, alias: [.text("Fuente")]).text == "Fuente (posición 12)")
        #expect(
            texts("Nº %1$d, de %2$s, a la vista").label(revealed: 1, alias: [.text("B")]).text
                == "Nº 1, de B, a la vista")
    }

    /// El código de un carácter señalado del alias se resalta donde cae, no
    /// donde el rótulo repita esas mismas letras.
    @Test func markedCharacterOfTheAliasIsHighlightedWhereItFalls() throws {
        let label = texts("[U+202E] %1$d · %2$s!").label(revealed: 3, alias: [.text("B"), .code("U+202E"), .text("A")])

        #expect(label.text == "[U+202E] 3 · B[U+202E]A!")
        #expect(label.spoken == "[U+202E] 3 · Binvisible U+202EA!")
        #expect(label.painted == "[U+202E] 3 · B\u{2066}[U+202E]\u{2069}A!")
        let mark = try #require(label.marks.first)
        #expect(label.marks.count == 1)
        #expect(
            (label.painted as NSString).substring(with: NSRange(location: mark.lowerBound, length: mark.count))
                == "[U+202E]")
        #expect(mark.lowerBound == 15)
    }

    /// Una traducción que olvida el hueco del alias no lo pierde: va detrás.
    @Test func translationWithoutAPlaceForTheAliasPutsItAfter() throws {
        let label = texts("Posición %1$d").label(revealed: 3, alias: [.code("U+200B"), .text("B")])

        #expect(label.text == "Posición 3 [U+200B]B")
        let mark = try #require(label.marks.first)
        #expect(
            (label.painted as NSString).substring(with: NSRange(location: mark.lowerBound, length: mark.count))
                == "[U+200B]")
    }

    @Test func aliasThatLooksLikeAHoleIsNotFilledAgain() {
        #expect(texts("Posición %1$d · %2$s").label(revealed: 3, alias: [.text("%1$d")]).text == "Posición 3 · %1$d")
    }

    @Test func privatePositionSaysOnlyItsNumber() {
        #expect(texts("x").label(private: 7) == "Posición 7 · privada")
    }

    @Test func summaryCountsWhatIsInSightAndWhatStaysPrivate() {
        let texts = catalog([
            .linesSummary: "%1$s y %2$s.", .linesSummaryRevealed: "%1$d a la vista",
            .linesSummaryPrivate: "%1$d privadas",
        ])

        #expect(texts.summary(Report.parse(Fixtures.contract("verified.json"))) == "1 a la vista y 2 privadas.")
    }
}

@Suite("Cuándo se tapa el contenido")
struct PrivacyCoverTests {
    private func cover(active: Bool, captured: Bool) -> PrivacyCover {
        var cover = PrivacyCover()
        cover.activate(active)
        cover.capture(captured)
        return cover
    }

    @Test func itStartsCovered() {
        #expect(PrivacyCover().covers)
    }

    /// La tabla entera: solo se ve delante, activa y sin captura.
    @Test(arguments: [(true, false, false), (true, true, true), (false, false, true), (false, true, true)])
    func contentIsSeenOnlyInFrontAndWithoutCapture(active: Bool, captured: Bool, covers: Bool) {
        #expect(cover(active: active, captured: captured).covers == covers)
    }

    @Test func leavingTheFrontCoversAndComingBackUncovers() {
        var cover = cover(active: true, captured: false)

        cover.activate(false)
        #expect(cover.covers)
        cover.activate(true)
        #expect(!cover.covers)
    }

    @Test func captureCoversWhileItLastsWhateverHappensMeanwhile() {
        var cover = cover(active: true, captured: false)

        cover.capture(true)
        #expect(cover.covers)
        cover.activate(false)
        cover.activate(true)
        #expect(cover.covers)
        cover.capture(false)
        #expect(!cover.covers)
    }

    @Test func endOfACaptureDoesNotUncoverTheSwitcher() {
        var cover = cover(active: false, captured: true)

        cover.capture(false)

        #expect(cover.covers)
    }
}

@Suite("Qué se hace con lo que entrega otra aplicación")
struct DeliveryTests {
    private let one = URL(fileURLWithPath: "/entregas/una.slines")
    private let two = URL(fileURLWithPath: "/entregas/otra.slines")

    @Test func oneDocumentIsOpened() {
        #expect(Delivery.of([one]) == .open(one))
    }

    @Test func severalDocumentsAreAllRefused() {
        #expect(Delivery.of([one, two]) == .refuse([one, two]))
        #expect(Delivery.of([one, one]) == .refuse([one, one]))
    }

    @Test func nothingIsNothing() {
        #expect(Delivery.of([]) == .nothing)
    }
}

@Suite("Estado de la pantalla")
struct ViewStateTests {
    private let verdict = ViewState.scan(4).result(Report.parse(Fixtures.contract("verified.json")))

    @Test func eachStateCarriesOnlyWhatIsItsOwn() {
        let home = ViewState.home(1, .cameraDenied)
        #expect(home.ticket == 1 && home.screen == .home && home.notice == .cameraDenied)
        #expect(home.report == nil && home.reference.isEmpty && home.comparison == .none)

        let progress = ScanEvent.parse(Fixtures.contract("scan-partial.json"))
        let scan = ViewState.scan(2).scanning(progress)
        #expect(scan.ticket == 2 && scan.screen == .scan && scan.progress == progress && scan.notice == .none)

        #expect(verdict.ticket == 4 && verdict.screen == .result && verdict.verified)
        #expect(verdict.progress == .waiting && verdict.reference.isEmpty && verdict.comparisons == 0)
    }

    @Test func verdictForgetsTheProgressOfItsReading() {
        let progress = ScanEvent.parse(Fixtures.contract("scan-partial.json"))

        #expect(ViewState.scan(2).scanning(progress).result(.rejected("X")).progress == .waiting)
    }

    @Test func writingAnotherReferenceRemovesTheResultOfTheOther() {
        let compared = verdict.typed("abc").compared(Comparison(status: .matched, code: ""))

        let corrected = compared.typed("abcd")

        #expect(compared.comparison.status == .matched && compared.reference == "abc")
        #expect(corrected.reference == "abcd" && corrected.comparison == .none)
        #expect(corrected.report == verdict.report && corrected.ticket == 4 && corrected.screen == .result)
    }

    /// El mismo resultado otra vez es una respuesta nueva: la pantalla la
    /// distingue y la anuncia de nuevo.
    @Test func comparingAgainWithTheSameResultIsANewAnswer() {
        let matched = Comparison(status: .matched, code: "")
        let first = verdict.typed("abc").compared(matched)

        let second = first.compared(matched)

        #expect(first.comparisons == 1 && second.comparisons == 2)
        #expect(first != second)
        #expect(second.comparison == matched && second.reference == "abc")
    }

    @Test func onlyAWrittenReferenceOfACheckedDeliveryCanBeCompared() {
        #expect(!verdict.canCompare)
        #expect(!verdict.typed("  \n\t ").canCompare)
        #expect(verdict.typed(" abc ").canCompare)
        #expect(!ViewState.scan(1).result(.rejected("X")).typed("abc").canCompare)
        #expect(!ViewState.home(1, .none).typed("abc").canCompare)
    }
}

@Suite("Voz de cada idioma")
struct VoiceLanguageTests {
    @Test func eachLanguageIsSpokenWithAVoiceThatExists() {
        #expect(Language.spanish.voice == "es")
        #expect(Language.english.voice == "en")
        #expect(Language.catalan.voice == "ca")
        #expect(Language.valencian.voice == "ca")
        #expect(Language.basque.voice == "eu")
        #expect(Language.galician.voice == "gl")
        #expect(Language.aranese.voice == nil)
    }

    @Test func textsOfTheSystemLanguageAreSpokenWithTheSystemVoice() {
        #expect(catalog().voice == nil)
        #expect(catalog(language: .basque).voice == "eu")
    }
}
