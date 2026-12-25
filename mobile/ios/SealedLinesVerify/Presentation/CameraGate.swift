/// Cuándo se enciende y se suelta la cámara: está encendida solo con la
/// pantalla de lectura delante, y cada lectura tiene la suya. Sin clases de la
/// plataforma; quien la usa abre y cierra el dispositivo.
struct CameraGate {
    /// Identificador de la lectura que tiene la cámara encendida; `nil` si está apagada.
    private var lit: Int64?

    /// La lectura de `state` necesita cámara ahora.
    private static func reading(_ state: ViewState, _ foreground: Bool) -> Bool {
        foreground && state.screen == .scan
    }

    /// `true` si hay que soltar la cámara encendida: ya no se lee, la
    /// aplicación no está delante o la lectura es otra.
    mutating func release(_ state: ViewState, foreground: Bool) -> Bool {
        if lit == nil || (Self.reading(state, foreground) && lit == state.ticket) {
            return false
        }
        lit = nil
        return true
    }

    /// `true` si hay que encender una cámara para la lectura de `state`.
    mutating func acquire(_ state: ViewState, foreground: Bool) -> Bool {
        if lit != nil || !Self.reading(state, foreground) {
            return false
        }
        lit = state.ticket
        return true
    }
}
