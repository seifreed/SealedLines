import Foundation
import Testing
import UIKit

@testable import SealedLinesVerify

/// El núcleo Rust de verdad, enlazado en la aplicación, con los ejemplos
/// públicos de `examples/`. Las llamadas pasan por la cola del núcleo, como en
/// la aplicación, y una detrás de otra: la sesión del núcleo es una sola.
@Suite("Núcleo real", .serialized)
struct CoreIntegrationTests {
    private let engine = CoreEngine()

    /// Lo que dice `esperado.json` de cada carpeta de ejemplos.
    private struct Expected {
        let receiptId: String
        let firstVisible: [Int]
        let positions: Int?

        init(_ folder: String) throws {
            let json = try JSONSerialization.jsonObject(with: Fixtures.data("\(folder)/esperado.json"))
            let fields = try #require(json as? [String: Any])
            receiptId = try #require(fields["receiptId"] as? String)
            firstVisible = try #require(fields["firstVisible"] as? [Int])
            positions = fields["positions"] as? Int
        }
    }

    /// En la cola del núcleo y con la sesión vacía antes y después.
    @MainActor
    private func core<Answer: Sendable>(_ call: @Sendable (CoreEngine) throws -> Answer) rethrows -> Answer {
        try AppServices.shared.coreQueue.sync {
            engine.reset()
            defer {
                engine.reset()
            }
            return try call(engine)
        }
    }

    private func example(_ path: String) throws -> Data {
        let bytes = try FileSource(url: Fixtures.url(path), copies: Copies(container: [], inboxes: [])).read(
            limit: engine.fileLimit())
        try #require(!bytes.isEmpty)
        return bytes
    }

    /// Sin ningún byte que entregar, el núcleo recibe una longitud de cero, con
    /// el puntero que haya o con ninguno (su cabecera lo admite), y contesta
    /// con su rechazo.
    @MainActor
    @Test func nothingToHandOverReachesTheCoreAsNoBytes() throws {
        let empty = try core { Report.parse(try $0.openFile(Data())) }
        let compared = try core { Comparison.parse(try $0.compare("")) }

        #expect(empty == .rejected("PROTO_FORMAT"))
        #expect(compared == Comparison(status: .unavailable, code: ""))
    }

    /// Cada respuesta del núcleo se libera en su lado en cuanto se ha copiado:
    /// la aplicación no acumula las proyecciones, que llevan el texto de los
    /// mensajes. Sin liberarlas, cada llamada deja un bloque de memoria más.
    /// Otras pruebas reservan memoria a la vez, así que se mide varias veces
    /// y vale la vez que menos crece.
    @MainActor
    @Test func answersOfTheCoreAreFreedOnceTheyHaveBeenCopied() throws {
        let calls = 2000
        let growth = (0..<5).map { _ in
            let before = Self.blocksInUse()
            core { engine in
                for _ in 0..<calls {
                    _ = try? engine.openFile(Data())
                }
            }
            return Self.blocksInUse() - before
        }

        #expect(try #require(growth.min()) < calls / 2, "\(growth)")
    }

    /// Bloques de memoria que el proceso tiene reservados ahora.
    private static func blocksInUse() -> Int {
        var statistics = malloc_statistics_t()
        malloc_zone_statistics(nil, &statistics)
        return Int(statistics.blocks_in_use)
    }

    @Test func limitsAreTheOnesOfTheFormat() {
        #expect(engine.fileLimit() == 12 * 1024 * 1024 + 1)
        #expect(engine.pixelLimit() == 1_000_000)
    }

    /// Una medida que no cabe en la cabecera de C no llega al núcleo.
    @Test func imageWhoseMeasuresDoNotFitIsAFailureNotACallToTheCore() {
        for (width, height) in [(-1, 1), (1, -1), (Int(UInt32.max) + 1, 1), (1, Int(UInt32.max) + 1)] {
            #expect(throws: CoreEngine.NoAnswer.self, "\(width)×\(height)") {
                try engine.scanFrame(width: width, height: height, luma: Data([0]))
            }
        }
    }

    /// La pantalla que compone la aplicación de verdad copia en el
    /// portapapeles del sistema: vacío antes, tiene después un elemento de
    /// texto. Qué texto es y que no sale del dispositivo lo prueba
    /// `copiedTextIsOnePlainTextItemThatStaysOnThisDevice`.
    @MainActor
    @Test func screenOfTheRealApplicationCopiesToThePasteboardOfTheSystem() {
        let shell = AppServices.shared.newShell()
        UIPasteboard.general.items = []
        defer {
            UIPasteboard.general.items = []
            shell.close()
        }
        #expect(UIPasteboard.general.numberOfItems == 0)
        let written = UIPasteboard.general.changeCount

        shell.copy("texto sintético copiado")

        #expect(SystemPasteboard.holdsOnePlainText)
        #expect(UIPasteboard.general.changeCount != written)
    }

    /// Duodécima auditoría, menor 3. La pantalla de la aplicación de verdad
    /// conoce los buzones de entrada de la aplicación: al arrancar borra la
    /// copia que el sistema dejó en uno al entregarle un documento.
    @MainActor
    @Test func screenOfTheRealApplicationSweepsTheCopiesTheSystemLeftInItsInbox() throws {
        let identifier = try #require(Bundle.main.bundleIdentifier)
        let inbox = FileManager.default.temporaryDirectory.appendingPathComponent("\(identifier)-Inbox")
        try FileManager.default.createDirectory(at: inbox, withIntermediateDirectories: true)
        let copy = inbox.appendingPathComponent("copia-\(UUID().uuidString).slines")
        try Data("copia sintética".utf8).write(to: copy)
        let shell = AppServices.shared.newShell()
        defer {
            try? FileManager.default.removeItem(at: copy)
            shell.close()
        }

        shell.launch(delivered: [])

        #expect(!FileManager.default.fileExists(atPath: copy.path))
    }

    /// Y lo que le entregan de más, que no abre, tampoco se queda.
    @MainActor
    @Test func screenOfTheRealApplicationDiscardsTheCopiesItRefuses() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("entrega-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let copies = ["una.slines", "otra.slines"].map(folder.appendingPathComponent)
        for copy in copies {
            try Data("copia sintética".utf8).write(to: copy)
        }
        let shell = AppServices.shared.newShell()
        defer {
            try? FileManager.default.removeItem(at: folder)
            shell.close()
        }

        shell.deliver(copies)

        #expect(copies.allSatisfy { !FileManager.default.fileExists(atPath: $0.path) })
    }

    @MainActor
    @Test(arguments: ["interop", "interop-v2"])
    func initialDeliveryIsVerifiedWithTheReferenceAndPositionsOfItsExample(folder: String) throws {
        let expected = try Expected(folder)
        let bytes = try example("\(folder)/01-inicial.slines")

        let report = try core { Report.parse(try $0.openFile(bytes)) }

        #expect(report.status == .verified)
        #expect(report.receiptId == expected.receiptId)
        #expect(report.positions.filter(\.revealed).map(\.position) == expected.firstVisible)
        if let positions = expected.positions {
            #expect(report.positions.count == positions)
        }
        #expect(report.positions.map(\.position) == Array(1...report.positions.count))
    }

    @MainActor
    @Test func revealedMessageOfTheFirstExampleIsTheSignedOne() throws {
        let bytes = try example("interop/01-inicial.slines")

        let report = try core { Report.parse(try $0.openFile(bytes)) }

        #expect(report.positions.count == 3)
        let content = try #require(report.positions.last?.content)
        #expect(Shown.of(content.text) { $0 }.text == "Si haces eso, no vuelvas mañana.")
        #expect(!Shown.of(content.alias) { $0 }.text.isEmpty)
    }

    @MainActor
    @Test(arguments: ["interop", "interop-v2"])
    func alteredDeliveryIsRejectedWithACodeThatHasText(folder: String) throws {
        var altered = try example("\(folder)/01-inicial.slines")
        let signature = altered.count - 40
        altered[signature] = altered[signature] == UInt8(ascii: "A") ? UInt8(ascii: "B") : UInt8(ascii: "A")

        let report = try core { [altered] in Report.parse(try $0.openFile(altered)) }

        #expect(report.status == .rejected)
        #expect(report.code == "PROTO_SIGNATURE")
        #expect(Texts.rejection(report.code) == .rejectProtoSignature)
    }

    @MainActor
    @Test(arguments: [
        ("interop/02-pedir-contexto.slines", "request"), ("interop/03-ampliacion.slines", "grant"),
        ("interop/04-pedir-privado.slines", "request"), ("interop-v2/02-pedir-contexto.slines", "request"),
        ("interop-v2/03-ampliacion.slines", "grant"), ("interop-v2/04-pedir-relleno.slines", "request"),
    ])
    func requestsAndGrantsAreNotInitialDeliveries(path: String, kind: String) throws {
        let bytes = try example(path)

        let report = try core { Report.parse(try $0.openFile(bytes)) }

        #expect(report.status == .unsupported)
        #expect(report.kind == kind)
        #expect(Texts.unsupported(report.kind) != .unsupportedOther)
    }

    @MainActor
    @Test func theOtherReceiptOfTheExamplesHasItsOwnReference() throws {
        let json = try JSONSerialization.jsonObject(with: Fixtures.data("interop/esperado.json"))
        let other = try #require((json as? [String: Any])?["otherReceiptId"] as? String)
        let bytes = try example("interop/05-otro-recibo.slines")

        let report = try core { Report.parse(try $0.openFile(bytes)) }

        #expect(report.status == .verified)
        #expect(report.receiptId == other)
    }

    @MainActor
    @Test(arguments: [Data(), Data("no es una entrega".utf8), Data([0xFF, 0x00, 0xFE]), Data("{}".utf8)])
    func whatIsNotADeliveryIsRejectedWithAKnownCode(bytes: Data) throws {
        let report = try core { Report.parse(try $0.openFile(bytes)) }

        #expect(report.status == .rejected)
        #expect(Texts.rejection(report.code) != .rejectUnknown, "\(report.code)")
    }

    @MainActor
    @Test func fileOverTheLimitIsRejectedByTheCore() throws {
        let limit = engine.fileLimit()

        let report = try core { Report.parse(try $0.openFile(Data(count: limit))) }

        #expect(report.status == .rejected)
        #expect(report.code == "PROTO_LIMIT")
    }

    @MainActor
    @Test func dictatedReferenceIsComparedWithTheCheckedReceipt() throws {
        let expected = try Expected("interop")
        let bytes = try example("interop/01-inicial.slines")

        let (matched, other, empty) = try core { engine in
            _ = try engine.openFile(bytes)
            return (
                Comparison.parse(try engine.compare(expected.receiptId)),
                Comparison.parse(try engine.compare("eQsGave_jq3dHWmTmV9APEwjlByY0resHxryt0dhxW4")),
                Comparison.parse(try engine.compare(""))
            )
        }

        #expect(matched.status == .matched)
        #expect(other.status == .mismatch)
        #expect(Texts.comparison(other) == .rejectProtoCompareMismatch)
        #expect(empty.status == .mismatch)
    }

    @MainActor
    @Test func nothingIsComparedWithoutACheckedReceiptNorAfterForgettingIt() throws {
        let expected = try Expected("interop")
        let bytes = try example("interop/01-inicial.slines")
        let rejected = Data("no es una entrega".utf8)

        let (before, afterRejection, afterReset) = try core { engine in
            let before = Comparison.parse(try engine.compare(expected.receiptId))
            _ = try engine.openFile(bytes)
            _ = try engine.openFile(rejected)
            let afterRejection = Comparison.parse(try engine.compare(expected.receiptId))
            _ = try engine.openFile(bytes)
            engine.reset()
            return (before, afterRejection, Comparison.parse(try engine.compare(expected.receiptId)))
        }

        #expect(before.status == .unavailable)
        #expect(afterRejection.status == .unavailable)
        #expect(afterReset.status == .unavailable)
    }

    @MainActor
    @Test func imageWithoutCodesIsIdleAndABadImageIsANoticeWithText() throws {
        let (blank, short, none, huge) = try core { engine in
            (
                ScanEvent.parse(
                    try engine.scanFrame(width: 64, height: 64, luma: Data(repeating: 255, count: 64 * 64))),
                ScanEvent.parse(try engine.scanFrame(width: 64, height: 64, luma: Data(count: 10))),
                ScanEvent.parse(try engine.scanFrame(width: 0, height: 0, luma: Data())),
                ScanEvent.parse(try engine.scanFrame(width: 2000, height: 2000, luma: Data(count: 16)))
            )
        }

        #expect(blank == .waiting)
        for notice in [short, none, huge] {
            #expect(notice.status == .notice)
            #expect(notice.code == "QR_IMAGE")
            #expect(Texts.notice(notice.code) == .noticeQrImage)
        }
    }

    /// Cada estado nuevo de la aplicación de verdad pide el inicio: su
    /// petición es la vigente y deja sin vigencia la del anterior.
    @MainActor
    @Test func everyNewStateOfTheRealApplicationTakesTheCore() {
        let first = AppServices.shared.newPresenter()
        let second = AppServices.shared.newPresenter()
        defer { second.close() }

        #expect(first.state.ticket > 0)
        #expect(second.state.ticket > first.state.ticket)
    }

    /// El recorrido entero, con los hilos de la aplicación y el núcleo real.
    @MainActor
    @Test func applicationOpensComparesAndForgetsWithTheRealCore() async throws {
        let expected = try Expected("interop")
        let screen = FakeScreen()
        let presenter = AppServices.shared.newPresenter()
        presenter.attach(screen)

        presenter.open(
            FileSource(url: try Fixtures.url("interop/01-inicial.slines"), copies: Copies(container: [], inboxes: [])))
        try await wait { presenter.state.screen == .result }
        #expect(presenter.state.report?.receiptId == expected.receiptId)
        #expect(screen.rendered.map(\.notice).contains(.working))

        presenter.reference(expected.receiptId)
        presenter.compare()
        try await wait { presenter.state.comparison.status != Comparison.Status.none }
        #expect(presenter.state.comparison.status == .matched)

        presenter.home()
        presenter.reference(expected.receiptId)
        #expect(presenter.state.screen == .home && presenter.state.report == nil)
        let forgotten = try AppServices.shared.coreQueue.sync {
            Comparison.parse(try engine.compare(expected.receiptId))
        }
        #expect(forgotten.status == .unavailable)
        presenter.close()
    }

    @MainActor
    private func wait(_ done: @MainActor () -> Bool) async throws {
        for _ in 0..<500 where !done() {
            try await Task.sleep(for: .milliseconds(10))
        }
        try #require(done(), "El núcleo no contestó a tiempo")
    }
}
