/// Códigos de rechazo que no vienen del verificador sino de la frontera con el
/// núcleo. Valen igual para un veredicto, para una lectura con la cámara y para
/// un cotejo, así que no son de ninguno de los tres.
enum BoundaryCode {
    /// Código con el que el núcleo avisa de que no pudo escribir su respuesta.
    static let `internal` = "MOBILE_INTERNAL"

    /// Código propio de esta aplicación: la respuesta del núcleo no se entiende
    /// entera. Nunca lo envía el núcleo.
    static let unreadable = "MOBILE_UNREADABLE"

    /// Código del rechazo con el que la frontera del núcleo contesta, en
    /// cualquiera de sus funciones, a una entrada que no admite o a un fallo
    /// interno. Fuera de un veredicto solo se entiende con ese código: lo demás
    /// no es una respuesta de la lectura ni del cotejo. Quien llama ya ha
    /// leído que es un rechazo.
    static func failure(_ fields: Fields) throws(Unreadable) -> String {
        try fields.only("status", "code")
        guard try fields.name("code") == `internal` else {
            throw Unreadable()
        }
        return `internal`
    }
}
