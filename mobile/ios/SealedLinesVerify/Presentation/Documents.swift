import Foundation

/// Los documentos que la persona elige o que entrega otra aplicación. Nada se
/// guarda: cuando el sistema deja una copia dentro de la aplicación para
/// entregar un documento, la copia se borra al leerla, al rechazarla o, si el
/// proceso murió antes, en el arranque siguiente.
protocol Documents {
    /// Origen de los bytes de ese documento.
    func source(_ url: URL) -> Source

    /// Borra, de esos documentos, las copias que el sistema dejó en la
    /// aplicación. Un documento que está en su sitio no se toca.
    func discard(_ urls: [URL])

    /// Borra toda copia que el sistema dejara en la aplicación, salvo las de
    /// `keeping`: las que quedaron de un uso anterior sin leer.
    func sweep(keeping: [URL])
}

/// Qué se hace con lo que entrega otra aplicación («Abrir con», «Compartir»).
///
/// La sesión del núcleo guarda un solo recibo y la pantalla del veredicto no
/// dice de qué archivo es. Con varios documentos a la vez, comprobar uno
/// cualquiera dejaría a la persona con un veredicto que puede atribuir a otro:
/// no se comprueba ninguno y se dice que no se abrió.
enum Delivery: Equatable {
    /// No llegó nada.
    case nothing
    case open(URL)
    /// Llegaron varios: ninguno se comprueba y ninguna copia se queda.
    case refuse([URL])

    static func of(_ urls: [URL]) -> Delivery {
        switch urls.count {
        case 0: .nothing
        case 1: .open(urls[0])
        default: .refuse(urls)
        }
    }
}
