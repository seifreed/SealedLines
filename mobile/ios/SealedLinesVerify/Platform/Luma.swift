import Foundation

/// La luminancia de una imagen de la cámara, tal como la espera el núcleo: una
/// fila detrás de otra, sin nada entre ellas.
enum Luma {
    /// Copia el plano de luminancia de una imagen. El sistema puede alinear
    /// cada fila a más bytes de los que tiene de ancho (`stride`): lo que sobra
    /// al final de cada fila no es imagen y no se copia.
    ///
    /// - Parameters:
    ///   - plane: primer byte del plano, con al menos `stride * (height - 1) + width` bytes
    ///   - stride: bytes que ocupa cada fila en el plano
    /// - Returns: `width * height` bytes, o `nil` si las medidas no son las de una imagen
    static func copy(plane: UnsafeRawPointer, width: Int, height: Int, stride: Int) -> Data? {
        guard width > 0, height > 0, stride >= width else {
            return nil
        }
        let bytes = plane.assumingMemoryBound(to: UInt8.self)
        var luma = Data(capacity: width * height)
        for row in 0..<height {
            luma.append(bytes + row * stride, count: width)
        }
        return luma
    }
}
