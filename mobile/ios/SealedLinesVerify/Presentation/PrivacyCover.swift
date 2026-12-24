/// Cuándo se tapa el contenido de la ventana. Solo se ve con la aplicación
/// delante y activa, y sin que la pantalla se esté grabando o duplicando: en el
/// selector de aplicaciones, al pasar a segundo plano y durante una captura lo
/// que queda a la vista es la tapa. Empieza tapada: nada se enseña hasta que el
/// sistema dice que la aplicación está delante.
struct PrivacyCover: Equatable, Sendable {
    /// La escena está delante y recibe lo que hace la persona.
    private(set) var active = false
    /// La pantalla se está grabando o duplicando.
    private(set) var captured = false

    /// El contenido está tapado.
    var covers: Bool {
        !active || captured
    }

    /// La escena pasa a estar activa o deja de estarlo.
    mutating func activate(_ active: Bool) {
        self.active = active
    }

    /// La pantalla empieza a grabarse o a duplicarse, o deja de hacerlo.
    mutating func capture(_ captured: Bool) {
        self.captured = captured
    }
}
