import Foundation
import Testing
import UIKit
import UniformTypeIdentifiers

@testable import SealedLinesVerify

/// Recursos del objetivo de pruebas: los contratos del repositorio, copiados tal cual.
enum Fixtures {
    private final class Marker {}

    static let bundle = Bundle(for: Marker.self)

    static func url(_ path: String) throws -> URL {
        try #require(bundle.resourceURL).appendingPathComponent(path)
    }

    static func data(_ path: String) throws -> Data {
        try Data(contentsOf: url(path))
    }

    /// Ejemplo del contrato JSON del núcleo, el mismo que usan las pruebas de Android.
    static func contract(_ name: String) -> String {
        (try? String(decoding: data("contract/\(name)"), as: UTF8.self)) ?? ""
    }
}

/// Hilo de pega: guarda las tareas y las ejecuta a petición, en orden.
final class FakeThread: @unchecked Sendable {
    private var tasks: [@Sendable () -> Void] = []

    var executor: Executor {
        { [self] task in tasks.append(task) }
    }

    var isEmpty: Bool {
        tasks.isEmpty
    }

    func run() {
        while !tasks.isEmpty {
            tasks.removeFirst()()
        }
    }
}

/// Hilo principal de pega: como `FakeThread`, con tareas que el tipo aísla en
/// el hilo principal.
final class FakeMainThread: @unchecked Sendable {
    private var tasks: [@MainActor @Sendable () -> Void] = []

    var executor: MainExecutor {
        { [self] task in tasks.append(task) }
    }

    var isEmpty: Bool {
        tasks.isEmpty
    }

    @MainActor
    func run() {
        while !tasks.isEmpty {
            tasks.removeFirst()()
        }
    }
}

/// Núcleo de pega: responde con los ejemplos del contrato y anota las llamadas.
final class FakeEngine: Engine, @unchecked Sendable {
    struct Broken: Error {}

    static let fileLimit = 4096
    static let pixelLimit = 640 * 480

    var calls: [String] = []
    var file = Fixtures.contract("verified.json")
    var frame = Fixtures.contract("scan-partial.json")
    var comparison = Fixtures.contract("compared-matched.json")
    /// Hay un recibo comprobado en la sesión del núcleo.
    var holdsReceipt = false
    /// Tramas en la lectura en curso del núcleo.
    var frames = 0
    /// Toda llamada al verificador falla.
    var broken = false

    func fileLimit() -> Int {
        Self.fileLimit
    }

    func pixelLimit() -> Int {
        Self.pixelLimit
    }

    func openFile(_ bytes: Data) throws -> String {
        calls.append("openFile")
        if broken {
            throw Broken()
        }
        frames = 0
        holdsReceipt = true
        return file
    }

    func scanFrame(width: Int, height: Int, luma: Data) throws -> String {
        calls.append("scanFrame")
        if broken {
            throw Broken()
        }
        frames += 1
        return frame
    }

    func compare(_ reference: String) throws -> String {
        calls.append("compare \(reference)")
        if broken {
            throw Broken()
        }
        return comparison
    }

    func reset() {
        calls.append("reset")
        holdsReceipt = false
        frames = 0
    }
}

/// Pantalla de pega: anota cada estado que se le pide pintar.
@MainActor
final class FakeScreen: PresenterView {
    var rendered: [ViewState] = []

    func render(_ state: ViewState) {
        rendered.append(state)
    }

    var last: ViewState? {
        rendered.last
    }
}

/// Archivo de pega.
struct FakeSource: Source {
    struct Unreadable: Error {}

    static let file = Data([1, 2, 3])

    var bytes: Data? = FakeSource.file
    var asked: (@Sendable (Int) -> Void)?

    func read(limit: Int) throws -> Data {
        asked?(limit)
        guard let bytes else {
            throw Unreadable()
        }
        return bytes
    }
}

/// Documentos de pega: anota qué se abre, qué copias se descartan y qué
/// limpieza se pide, y deja elegir lo que se lee de cada uno.
final class FakeDocuments: Documents {
    var opened: [URL] = []
    var discarded: [[URL]] = []
    var swept: [[URL]] = []
    /// Lo que pasó, en orden.
    var log: [String] = []
    var bytes: Data? = FakeSource.file

    func source(_ url: URL) -> Source {
        opened.append(url)
        log.append("source")
        return FakeSource(bytes: bytes)
    }

    func discard(_ urls: [URL]) {
        discarded.append(urls)
        log.append("discard")
    }

    func sweep(keeping: [URL]) {
        swept.append(keeping)
        log.append("sweep")
    }
}

/// Lo que el portapapeles del sistema dice que tiene, sin pedirle el contenido.
///
/// El contenido de un elemento no está en el proceso: el sistema lo pide a su
/// servicio de portapapeles y espera la respuesta. En el simulador de iOS 26.5,
/// pedirlo justo después de escribir, con la aplicación recién arrancada, se
/// queda a veces sin respuesta para siempre: la prueba que leía
/// `UIPasteboard.general.string` no volvía en una de cada cinco ejecuciones,
/// tampoco leyendo fuera del hilo principal (decisión 0046). Cuántos elementos
/// hay y de qué tipo son se contesta sin cargar ninguno. Qué texto se escribe
/// lo afirma `copiedTextIsOnePlainTextItemThatStaysOnThisDevice` sobre la
/// llamada misma.
@MainActor
enum SystemPasteboard {
    /// El portapapeles general tiene un solo elemento, de texto plano.
    static var holdsOnePlainText: Bool {
        let general = UIPasteboard.general
        return general.numberOfItems == 1 && general.hasStrings
            && general.types == [UTType.utf8PlainText.identifier]
    }
}

/// Portapapeles de pega: anota lo que se le pide copiar.
@MainActor
final class FakeClipboard: Clipboard {
    var copied: [String] = []

    func copy(_ text: String) {
        copied.append(text)
    }
}

/// Textos de pega: los de una tabla, y la clave si falta.
func catalog(_ texts: [TextKey: String] = [:], language: Language? = nil) -> Catalog {
    let table = Dictionary(uniqueKeysWithValues: texts.map { ($0.key.rawValue, $0.value) })
    return Catalog(language: language, locale: Locale(identifier: "es")) { table[$0] ?? $0 }
}

/// Un `Presenter` con su núcleo y sus hilos de pega, que solo avanzan cuando la
/// prueba lo dice: así se reproduce cada orden de llegada de los resultados.
@MainActor
final class Stage {
    let engine = FakeEngine()
    let requests = Requests()
    let io = FakeThread()
    let core = FakeThread()
    let main = FakeMainThread()
    let screen = FakeScreen()
    let diagnostics = DiagnosticSpy()
    private(set) lazy var presenter = newPresenter()

    /// Otro estado sobre la misma sesión del núcleo, como el de otra pantalla.
    func newPresenter() -> Presenter {
        Presenter(
            engine: engine, requests: requests, io: io.executor, core: core.executor,
            main: main.executor, diagnostics: diagnostics)
    }

    func settle() {
        while !io.isEmpty || !core.isEmpty || !main.isEmpty {
            io.run()
            core.run()
            main.run()
        }
    }

    func openAndVerify() {
        presenter.open(FakeSource())
        settle()
    }

    var state: ViewState {
        presenter.state
    }

    /// Una lectura con la cámara ya empezada; devuelve su identificador.
    func scanning() -> Int64 {
        presenter.scan()
        settle()
        return presenter.state.ticket
    }

    func frame(_ ticket: Int64) {
        presenter.frame(ticket, width: 1, height: 1, luma: Data([0]))
        settle()
    }
}

final class DiagnosticSpy: DiagnosticSink, @unchecked Sendable {
    private let lock = NSLock()
    private var recorded: [DiagnosticEvent] = []

    func record(_ event: DiagnosticEvent) {
        lock.lock()
        recorded.append(event)
        lock.unlock()
    }

    var events: [DiagnosticEvent] {
        lock.lock()
        defer { lock.unlock() }
        return recorded
    }
}
