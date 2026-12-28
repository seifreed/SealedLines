import Foundation
import Testing

@testable import SealedLinesVerify

/// El estado de la aplicación con hilos de pega: cada orden de llegada de los
/// resultados, sin interfaz y sin núcleo.
/// El contador de peticiones de la sesión del núcleo.
@Suite("Peticiones")
struct RequestsTests {
    @Test func requestsAreCountedOneByOneFromNone() {
        let requests = Requests()

        #expect(requests.current() == 0)
        #expect(requests.next() == 1)
        #expect(requests.next() == 2)
        #expect(requests.current() == 2)
    }

    /// Un estado recién creado, sin pedir nada, es el de la sesión todavía sin
    /// peticiones: es el vigente.
    @MainActor
    @Test func stateThatHasAskedNothingIsTheOneInForce() {
        let stage = Stage()

        #expect(stage.presenter.state.ticket == stage.requests.current())
        #expect(stage.presenter.state == .home(0, .none))
    }

    /// Una petición ya sustituida no tiene respuesta, tampoco la de un archivo
    /// que no se pudo leer: primero se mira si sigue vigente. Con las dos
    /// comprobaciones en el otro orden, el archivo ilegible de una petición
    /// vieja contestaba «no se pudo leer», y solo el estado lo descartaba.
    @Test func replacedRequestHasNoAnswerNotEvenThatItsFileCouldNotBeRead() {
        let engine = FakeEngine()
        let requests = Requests()
        let worker = CoreWorker(engine: engine, requests: requests, diagnostics: DiagnosticSpy())
        let old = requests.next()
        let current = requests.next()

        #expect(worker.verify(old, nil) == nil)
        #expect(worker.verify(old, FakeSource.file) == nil)
        #expect(engine.calls.isEmpty)
        if case .unread? = worker.verify(current, nil) {
        } else {
            Issue.record("La petición vigente sin bytes es un archivo que no se pudo leer")
        }
    }
}

@MainActor
@Suite("Estado de la aplicación")
struct PresenterTests {
    let stage = Stage()

    private var presenter: Presenter { stage.presenter }
    private var engine: FakeEngine { stage.engine }

    // MARK: - Archivo

    @Test func startsAtHomeWithoutNotice() {
        #expect(stage.state.screen == .home)
        #expect(stage.state.notice == ViewState.Notice.none)
    }

    @Test func diagnosticEventsContainOnlyFixedCodes() {
        #expect(
            Set(DiagnosticEvent.allCases.map(\.rawValue)) == [
                "file_read_failed", "core_open_failed", "core_scan_failed", "core_compare_failed",
                "camera_unavailable",
            ])
    }

    /// La pantalla parte del estado que ya hay y recibe cada cambio posterior.
    @Test func screenIsPaintedEveryChangeFromTheMomentItIsAttached() {
        presenter.fileUnreadable()
        presenter.attach(stage.screen)
        #expect(stage.screen.rendered.isEmpty)

        presenter.home()

        #expect(stage.screen.rendered == [stage.state])
    }

    @Test func openingAFileSaysItIsWorkingAndThenShowsTheVerdict() {
        presenter.attach(stage.screen)

        presenter.open(FakeSource())

        #expect(stage.screen.last?.notice == .working)
        stage.settle()
        #expect(stage.screen.last?.screen == .result)
        #expect(stage.screen.last?.report?.status == .verified)
        #expect(stage.screen.last?.comparison.status == Comparison.Status.none)
    }

    @Test func rejectedFileShowsTheRejection() {
        engine.file = Fixtures.contract("rejected.json")

        stage.openAndVerify()

        #expect(stage.state.screen == .result)
        #expect(stage.state.report?.code == "PROTO_FORMAT")
    }

    @Test func fileThatCannotBeReadReturnsHomeWithoutAskingTheCore() {
        presenter.open(FakeSource(bytes: nil))
        stage.settle()

        #expect(stage.state.screen == .home)
        #expect(stage.state.notice == .fileUnreadable)
        #expect(!engine.calls.contains("openFile"))
        #expect(stage.diagnostics.events == [.fileReadFailed])
    }

    @Test func everyNewRequestEmptiesTheCoreFirst() {
        stage.openAndVerify()
        engine.calls.removeAll()

        stage.openAndVerify()

        #expect(engine.calls == ["reset", "openFile"])
    }

    @Test func fileIsReadUpToTheLimitOfTheCore() {
        let asked = Asked()
        presenter.open(FakeSource(asked: { asked.limit = $0 }))
        stage.settle()

        #expect(asked.limit == FakeEngine.fileLimit)
    }

    // MARK: - Resultados atrasados

    @Test func lateVerdictDoesNotCloseTheCodeReader() {
        presenter.open(FakeSource())
        stage.io.run()
        stage.core.run()

        presenter.scan()
        stage.settle()

        #expect(stage.state.screen == .scan)
        #expect(stage.state.report == nil)
    }

    @Test func lateVerdictLeavesNoReceiptInTheCore() {
        presenter.open(FakeSource())
        stage.io.run()
        stage.core.run()
        #expect(engine.holdsReceipt)

        presenter.home()
        stage.settle()

        #expect(!engine.holdsReceipt)
        #expect(engine.calls.last == "reset")
    }

    @Test func fileStillBeingReadWhenThePersonLeavesIsNeverGivenToTheCore() {
        presenter.open(FakeSource())

        presenter.home()
        stage.settle()

        #expect(!engine.calls.contains("openFile"))
        #expect(stage.state.screen == .home)
        #expect(stage.state.notice == ViewState.Notice.none)
    }

    @Test func lateVerdictOfAFirstFileDoesNotReplaceTheSecond() {
        presenter.open(FakeSource())
        stage.io.run()
        stage.core.run()
        engine.file = Fixtures.contract("rejected.json")

        stage.openAndVerify()

        #expect(stage.state.report?.code == "PROTO_FORMAT")
    }

    @Test func lateReadFailureDoesNotDisturbTheCodeReader() {
        presenter.open(FakeSource(bytes: nil))

        presenter.scan()
        stage.settle()

        #expect(stage.state.screen == .scan)
    }

    // MARK: - Cámara

    @Test func readingShowsProgressFrameByFrame() {
        let ticket = stage.scanning()

        stage.frame(ticket)

        #expect(stage.state.screen == .scan)
        #expect(stage.state.progress.status == .partial)
        #expect(stage.state.progress.received == 1)
    }

    @Test func imageWithoutCodesKeepsTheLastProgress() {
        let ticket = stage.scanning()
        stage.frame(ticket)
        engine.frame = Fixtures.contract("scan-idle.json")

        stage.frame(ticket)

        #expect(stage.state.progress.status == .partial)
    }

    @Test func noticeIsShownAndTheReadingGoesOn() {
        let ticket = stage.scanning()
        engine.frame = Fixtures.contract("scan-notice.json")

        stage.frame(ticket)

        #expect(stage.state.screen == .scan)
        #expect(stage.state.progress.status == .notice)
        #expect(!stage.state.progress.code.isEmpty)
    }

    @Test func completeTransferShowsItsVerdictAndNoFurtherImageIsAnalysed() {
        let ticket = stage.scanning()
        engine.frame = Fixtures.contract("scan-complete.json")

        stage.frame(ticket)
        stage.frame(ticket)

        #expect(stage.state.screen == .result)
        #expect(stage.state.report?.status == .verified)
        #expect(engine.calls.filter { $0 == "scanFrame" }.count == 1)
    }

    @Test func imageOfACancelledReadingNeverReachesTheCore() {
        let ticket = stage.scanning()
        presenter.home()
        stage.settle()

        stage.frame(ticket)

        #expect(!engine.calls.contains("scanFrame"))
        #expect(engine.frames == 0)
    }

    @Test func progressOfACancelledReadingDoesNotReopenTheReader() {
        let ticket = stage.scanning()
        presenter.frame(ticket, width: 1, height: 1, luma: Data([0]))

        presenter.home()
        stage.settle()

        #expect(stage.state.screen == .home)
    }

    @Test func cameraFailureReturnsHomeWithItsNotice() {
        let ticket = stage.scanning()

        presenter.cameraUnavailable(ticket)

        #expect(stage.state.screen == .home)
        #expect(stage.state.notice == .cameraUnavailable)
        #expect(stage.diagnostics.events == [.cameraUnavailable])
    }

    @Test func cameraFailureOfAnEarlierReadingIsIgnored() {
        let earlier = stage.scanning()
        presenter.home()
        _ = stage.scanning()

        presenter.cameraUnavailable(earlier)

        #expect(stage.state.screen == .scan)
        #expect(stage.diagnostics.events.isEmpty)
    }

    @Test func cameraFailureAfterTheVerdictDoesNotHideIt() {
        let ticket = stage.scanning()
        engine.frame = Fixtures.contract("scan-complete.json")
        stage.frame(ticket)

        presenter.cameraUnavailable(ticket)

        #expect(stage.state.screen == .result)
    }

    @Test func deniedPermissionIsExplainedAtHome() {
        presenter.cameraDenied()

        #expect(stage.state.screen == .home)
        #expect(stage.state.notice == .cameraDenied)
    }

    @Test func leavingTheForegroundEndsTheReading() {
        _ = stage.scanning()

        presenter.leave()
        stage.settle()

        #expect(stage.state.screen == .home)
        #expect(engine.calls.last == "reset")
    }

    @Test func leavingTheForegroundKeepsTheVerdict() {
        stage.openAndVerify()

        presenter.leave()

        #expect(stage.state.screen == .result)
        #expect(engine.holdsReceipt)
    }

    @Test func pixelLimitGivenToTheCameraIsTheOneOfTheCore() {
        #expect(presenter.pixelLimit == FakeEngine.pixelLimit)
    }

    /// El progreso de una lectura que llega cuando ya se ha empezado otra no
    /// es de la que está en pantalla.
    @Test func progressOfAReadingAlreadyReplacedByAnotherIsNotPainted() {
        let first = stage.scanning()
        presenter.frame(first, width: 1, height: 1, luma: Data([0]))

        presenter.scan()
        stage.settle()

        #expect(stage.state.screen == .scan && stage.state.ticket != first)
        #expect(stage.state.progress == .waiting)
    }

    @Test func sameProgressSeenAgainIsNotPaintedAgain() {
        presenter.attach(stage.screen)
        let ticket = stage.scanning()
        stage.frame(ticket)
        let painted = stage.screen.rendered.count
        // El control: la primera vez sí se pintó.
        #expect(stage.screen.last?.progress.status == .partial)

        stage.frame(ticket)

        #expect(stage.screen.rendered.count == painted)
    }

    @Test func sameNoticeSeenAgainIsNotPaintedAgain() {
        presenter.attach(stage.screen)
        let ticket = stage.scanning()
        engine.frame = Fixtures.contract("scan-notice.json")
        stage.frame(ticket)
        let painted = stage.screen.rendered.count
        #expect(stage.screen.last?.progress.status == .notice)

        stage.frame(ticket)

        #expect(stage.screen.rendered.count == painted)
    }

    @Test func progressAfterANoticeIsPaintedAgain() {
        presenter.attach(stage.screen)
        let ticket = stage.scanning()
        stage.frame(ticket)
        engine.frame = Fixtures.contract("scan-notice.json")
        stage.frame(ticket)
        engine.frame = Fixtures.contract("scan-partial.json")
        let painted = stage.screen.rendered.count

        stage.frame(ticket)

        #expect(stage.screen.rendered.count == painted + 1)
        #expect(stage.state.progress.status == .partial)
    }

    // MARK: - Cotejo

    @Test func matchingReferenceIsShownNextToTheVerdict() {
        stage.openAndVerify()
        presenter.reference("abc")

        presenter.compare()
        stage.settle()

        #expect(stage.state.comparison.status == .matched)
        #expect(stage.state.reference == "abc")
        #expect(engine.calls.last == "compare abc")
    }

    @Test func differentReferenceIsAMismatch() {
        stage.openAndVerify()
        engine.comparison = Fixtures.contract("compared-mismatch.json")
        presenter.reference("otra")

        presenter.compare()
        stage.settle()

        #expect(stage.state.comparison.status == .mismatch)
        #expect(stage.state.comparison.code == "PROTO_COMPARE_MISMATCH")
    }

    @Test func blankReferenceIsNotCompared() {
        stage.openAndVerify()
        presenter.reference("  \n")

        presenter.compare()
        stage.settle()

        #expect(!engine.calls.contains { $0.hasPrefix("compare") })
        #expect(stage.state.comparison.status == Comparison.Status.none)
    }

    @Test func nothingIsComparedWithoutACheckedDelivery() {
        engine.file = Fixtures.contract("rejected.json")
        stage.openAndVerify()
        presenter.reference("abc")

        presenter.compare()
        stage.settle()

        #expect(!engine.calls.contains { $0.hasPrefix("compare") })
        #expect(stage.state.reference.isEmpty)
    }

    @Test func lateComparisonIsNotShownAfterLeavingTheVerdict() {
        stage.openAndVerify()
        presenter.reference("abc")
        presenter.compare()
        stage.core.run()

        presenter.home()
        stage.settle()

        #expect(stage.state.screen == .home)
        #expect(stage.state.comparison.status == Comparison.Status.none)
    }

    @Test func comparisonAskedBeforeLeavingNeverReachesTheCoreAfterwards() {
        stage.openAndVerify()
        presenter.reference("abc")
        presenter.compare()

        presenter.home()
        stage.settle()

        #expect(!engine.calls.contains { $0.hasPrefix("compare") })
    }

    @Test func writingTheSameReferenceAgainKeepsItsComparison() {
        stage.openAndVerify()
        presenter.reference("abc")
        presenter.compare()
        stage.settle()

        presenter.reference("abc")

        #expect(stage.state.comparison.status == .matched)
    }

    @Test func correctingTheReferenceRemovesTheComparisonOfTheOther() {
        stage.openAndVerify()
        presenter.reference("abc")
        presenter.compare()
        stage.settle()

        presenter.reference("abcd")

        #expect(stage.state.comparison.status == Comparison.Status.none)
        #expect(stage.state.reference == "abcd")
    }

    @Test func comparisonOfAReferenceCorrectedMeanwhileIsNotShown() {
        stage.openAndVerify()
        presenter.reference("abc")
        presenter.compare()
        stage.core.run()

        presenter.reference("abcd")
        stage.settle()

        #expect(stage.state.comparison.status == Comparison.Status.none)
    }

    /// Cotejar otra vez la misma referencia da el mismo resultado, pero es
    /// una respuesta nueva: se pinta, y con ello se vuelve a anunciar.
    @Test func comparingTheSameReferenceAgainIsPaintedAsANewAnswer() {
        presenter.attach(stage.screen)
        stage.openAndVerify()
        presenter.reference("abc")
        presenter.compare()
        stage.settle()
        let first = stage.state

        presenter.compare()
        stage.settle()

        #expect(stage.state.comparison == first.comparison && stage.state.comparison.status == .matched)
        #expect(stage.state != first)
        #expect(stage.state.comparisons == first.comparisons + 1)
        #expect(stage.screen.last == stage.state)
    }

    @Test func nothingIsComparedWithoutAWrittenReference() {
        stage.openAndVerify()

        presenter.compare()
        presenter.reference("   ")
        presenter.compare()
        stage.settle()

        #expect(!engine.calls.contains { $0.hasPrefix("compare") })
        #expect(stage.state.comparison == .none && stage.state.comparisons == 0)
    }

    /// El archivo no llegó a entregarse: se dice en el inicio y lo que hubiera
    /// a la vista deja de estar vigente, como con cualquier petición nueva.
    @Test func fileThatWasNeverDeliveredIsSaidAtHomeAndEmptiesTheCore() {
        stage.openAndVerify()

        presenter.fileUnreadable()
        stage.settle()

        #expect(stage.state.screen == .home && stage.state.notice == .fileUnreadable)
        #expect(stage.state.report == nil)
        #expect(!engine.holdsReceipt)
    }

    @Test func referenceIsForgottenWithItsVerdict() {
        stage.openAndVerify()
        presenter.reference("abc")

        presenter.home()

        #expect(stage.state.reference.isEmpty)
    }

    @Test func comparisonThatCannotBeReadIsAFailureWithItsCode() {
        stage.openAndVerify()
        engine.comparison = "{\"status\":\"matched\",\"otro\":1}"
        presenter.reference("abc")

        presenter.compare()
        stage.settle()

        #expect(stage.state.comparison.status == .failed)
        #expect(stage.state.comparison.code == BoundaryCode.unreadable)
    }

    // MARK: - Lo que no se entiende y lo que falla

    @Test func verdictWithAnUnreadablePositionIsShownAsARejection() {
        engine.file = "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":2}]}"

        stage.openAndVerify()

        #expect(stage.state.report?.status == .rejected)
        #expect(stage.state.report?.code == BoundaryCode.unreadable)
        #expect(!stage.state.verified)
    }

    @Test func scanAnswerThatCannotBeReadEndsTheReadingWithARejection() {
        let ticket = stage.scanning()
        engine.frame = "{\"status\":\"partial\",\"received\":\"1\",\"total\":8}"

        stage.frame(ticket)

        #expect(stage.state.screen == .result)
        #expect(stage.state.report?.code == BoundaryCode.unreadable)
    }

    @Test func coreThatFailsOnAFileIsARejectionNotACrash() {
        engine.broken = true

        stage.openAndVerify()

        #expect(stage.state.report?.status == .rejected)
        #expect(stage.state.report?.code == BoundaryCode.internal)
        #expect(stage.diagnostics.events == [.coreOpenFailed])
    }

    @Test func coreThatFailsOnAnImageEndsTheReadingWithARejection() {
        let ticket = stage.scanning()
        engine.broken = true

        stage.frame(ticket)

        #expect(stage.state.screen == .result)
        #expect(stage.state.report?.code == BoundaryCode.internal)
        #expect(stage.diagnostics.events == [.coreScanFailed])
    }

    @Test func coreThatFailsOnAComparisonIsNeverAMatch() {
        stage.openAndVerify()
        engine.broken = true
        presenter.reference("abc")

        presenter.compare()
        stage.settle()

        #expect(stage.state.comparison.status == .failed)
        #expect(stage.state.comparison.code == BoundaryCode.internal)
        #expect(stage.diagnostics.events == [.coreCompareFailed])
    }

    // MARK: - Atrás y cierre

    @Test func backFromTheVerdictReturnsHomeAndForgetsIt() {
        stage.openAndVerify()

        presenter.back()
        stage.settle()

        #expect(stage.state.screen == .home)
        #expect(stage.state.report == nil)
        #expect(!engine.holdsReceipt)
    }

    @Test func backFromTheReadingReturnsHome() {
        _ = stage.scanning()

        presenter.back()

        #expect(stage.state.screen == .home)
    }

    /// No es una petición nueva: ni deja sin vigencia la que hay ni vacía el núcleo.
    @Test func backAtHomeChangesNothing() {
        presenter.open(FakeSource())
        let working = stage.state
        let calls = engine.calls

        presenter.back()

        #expect(stage.state == working)
        #expect(engine.calls == calls)
        stage.settle()
        #expect(stage.state.screen == .result)
    }

    @Test func closingTheScreenForgetsTheVerdictAndEmptiesTheCore() {
        stage.openAndVerify()

        presenter.close()
        stage.settle()

        #expect(stage.state.screen == .home)
        #expect(!engine.holdsReceipt)
    }

    @Test func closingAScreenAlreadyReplacedLeavesTheCoreToItsSuccessor() {
        stage.openAndVerify()
        let successor = stage.newPresenter()
        successor.open(FakeSource())
        stage.settle()
        #expect(successor.state.verified)

        presenter.close()
        stage.settle()

        #expect(engine.holdsReceipt)
        #expect(successor.state.verified)
    }

    @Test func fileOfAReplacedScreenNeverReachesTheCoreOfItsSuccessor() {
        presenter.open(FakeSource())
        let successor = stage.newPresenter()
        successor.home()
        engine.calls.removeAll()

        stage.settle()

        #expect(!engine.calls.contains("openFile"))
    }

    @Test func comparisonOfAReplacedScreenNeverReachesTheCoreOfItsSuccessor() {
        stage.openAndVerify()
        presenter.reference("abc")
        presenter.compare()
        let successor = stage.newPresenter()
        successor.home()

        stage.settle()

        #expect(!engine.calls.contains { $0.hasPrefix("compare") })
    }

    /// Decimotercera auditoría, menor 3. El cotejo ya ha pasado por el núcleo
    /// cuando la pantalla que la sustituye pide algo: su resultado llega con
    /// una petición que ya no es la vigente y no se pinta, aunque la referencia
    /// siga escrita.
    @Test func comparisonAnsweredAfterTheSuccessorAskedIsNotShownOnTheReplacedScreen() {
        stage.openAndVerify()
        presenter.reference("abc")
        presenter.compare()
        stage.core.run()
        #expect(engine.calls.last == "compare abc")
        let successor = stage.newPresenter()
        successor.home()

        stage.settle()

        #expect(presenter.state.reference == "abc")
        #expect(presenter.state.comparison.status == .none)
    }
}

/// Lo que se le pidió a un archivo de pega.
final class Asked: @unchecked Sendable {
    var limit = 0
}
