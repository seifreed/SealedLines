/// Cuándo se enciende y se suelta la cámara: está encendida solo con la
/// pantalla de lectura delante, y cada lectura tiene la suya. Sin clases de la
/// plataforma; quien la usa abre y cierra el dispositivo.
struct CameraGate {
    private var on = false
    private var ticket: Int64 = 0

    /// La lectura de `state` necesita cámara ahora.
    private static func reading(_ state: ViewState, _ foreground: Bool) -> Bool {
        foreground && state.screen == .scan
    }

    /// `true` si hay que soltar la cámara encendida: ya no se lee, la
    /// aplicación no está delante o la lectura es otra.
    mutating func release(_ state: ViewState, foreground: Bool) -> Bool {
        if !on || (Self.reading(state, foreground) && ticket == state.ticket) {
            return false
        }
        on = false
        return true
    }

    /// `true` si hay que encender una cámara para la lectura de `state`.
    mutating func acquire(_ state: ViewState, foreground: Bool) -> Bool {
        if on || !Self.reading(state, foreground) {
            return false
        }
        on = true
        ticket = state.ticket
        return true
    }
}
