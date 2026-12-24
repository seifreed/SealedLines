/// Dónde va lo que la persona copia de un texto revelado. Es contenido de la
/// entrega: quien lo implementa lo deja en el portapapeles de este dispositivo
/// y no lo pasa a los demás equipos de la persona.
@MainActor
protocol Clipboard {
    func copy(_ text: String)
}
