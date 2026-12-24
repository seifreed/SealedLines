import Foundation
import os

/// El verificador. Cada respuesta es una proyección JSON. Los dos límites son
/// constantes del núcleo: no tocan su sesión y se pueden pedir en cualquier
/// hilo. El resto solo se llama en el hilo del núcleo. Una llamada que falla
/// lanza un error, que quien la hace convierte en un rechazo.
protocol Engine: Sendable {
    /// Bytes que se leen de un archivo como máximo.
    func fileLimit() -> Int

    /// Píxeles que el lector admite en una imagen de cámara.
    func pixelLimit() -> Int

    func openFile(_ bytes: Data) throws -> String

    func scanFrame(width: Int, height: Int, luma: Data) throws -> String

    func compare(_ reference: String) throws -> String

    func reset()
}

/// Origen de los bytes de un archivo elegido por la persona.
protocol Source: Sendable {
    /// Los primeros `limit` bytes, o todos si son menos.
    func read(limit: Int) throws -> Data
}

/// Quien pinta el estado.
@MainActor
protocol PresenterView: AnyObject {
    func render(_ state: ViewState)
}

/// Dónde se ejecuta una tarea: un hilo, una cola o, en las pruebas, una lista
/// que solo avanza cuando la prueba lo dice.
typealias Executor = @Sendable (@escaping @Sendable () -> Void) -> Void

/// El hilo principal. Lo que se le da se ejecuta aislado en él, y lo dice el
/// tipo: pasar aquí otro hilo no compila.
typealias MainExecutor = @Sendable (@escaping @MainActor @Sendable () -> Void) -> Void

/// Contador de peticiones de la sesión del núcleo, que es una sola en todo el
/// proceso: lo comparten todos los estados que usan esa sesión.
final class Requests: Sendable {
    private let last = OSAllocatedUnfairLock(initialState: Int64(0))

    /// Identificador de la petición vigente.
    func current() -> Int64 {
        last.withLock { $0 }
    }

    /// Petición nueva: deja sin vigencia las anteriores.
    func next() -> Int64 {
        last.withLock {
            $0 += 1
            return $0
        }
    }
}
