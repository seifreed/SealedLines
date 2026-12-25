import Foundation
import SealedLinesCore

/// El verificador del núcleo Rust, el mismo que usa el escritorio, por su
/// cabecera de C (`sealedlines.h`). Cada función devuelve una proyección JSON
/// que hay que liberar; aquí no se decide nada.
struct CoreEngine: Engine {
    /// El núcleo no entregó una respuesta que se pueda leer como texto.
    struct NoAnswer: Error {}

    func fileLimit() -> Int {
        Int(clamping: sealedlines_file_limit())
    }

    func pixelLimit() -> Int {
        Int(clamping: sealedlines_pixel_limit())
    }

    func openFile(_ bytes: Data) throws -> String {
        try Self.answer(Self.withBytes(bytes) { sealedlines_open_file($0, $1) })
    }

    func scanFrame(width: Int, height: Int, luma: Data) throws -> String {
        guard let width = UInt32(exactly: width), let height = UInt32(exactly: height) else {
            throw NoAnswer()
        }
        return try Self.answer(Self.withBytes(luma) { sealedlines_scan_frame(width, height, $0, $1) })
    }

    func compare(_ reference: String) throws -> String {
        try Self.answer(Self.withBytes(Data(reference.utf8)) { sealedlines_compare($0, $1) })
    }

    func reset() {
        sealedlines_reset()
    }

    /// Los bytes como puntero y longitud. Sin ningún byte el puntero puede ser
    /// nulo: la cabecera lo admite con longitud cero.
    private static func withBytes<Answer>(
        _ bytes: Data, _ call: (UnsafePointer<UInt8>?, Int) -> Answer
    ) -> Answer {
        bytes.withUnsafeBytes { buffer in
            call(buffer.bindMemory(to: UInt8.self).baseAddress, buffer.count)
        }
    }

    /// La respuesta del núcleo como texto, ya liberada en su lado.
    private static func answer(_ pointer: UnsafeMutablePointer<CChar>?) throws -> String {
        guard let pointer else {
            throw NoAnswer()
        }
        defer {
            sealedlines_string_free(pointer)
        }
        guard let text = String(validatingCString: pointer) else {
            throw NoAnswer()
        }
        return text
    }
}
