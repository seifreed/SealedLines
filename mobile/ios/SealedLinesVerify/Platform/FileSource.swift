import Foundation

/// Bytes de un documento elegido por la persona o entregado por otra
/// aplicación, hasta el máximo del núcleo. El documento puede servirlo otro
/// proveedor (iCloud, una aplicación de archivos), que puede fallar de cualquier
/// manera: todo fallo suyo es un archivo que no se pudo abrir.
///
/// Nada se guarda. Cuando el sistema entrega una copia dentro de la carpeta de
/// la propia aplicación (lo hace con algunos «Abrir con» y «Compartir»), la
/// copia se borra en cuanto se ha leído.
struct FileSource: Source {
    let url: URL
    let copies: Copies
    var scope = Scope()

    func read(limit: Int) throws -> Data {
        // Solo se lee un archivo local: nunca una dirección de red.
        guard url.isFileURL else {
            throw CocoaError(.fileReadUnsupportedScheme)
        }
        let scoped = scope.enter(url)
        defer {
            if scoped {
                scope.leave(url)
            }
            copies.forget(url)
        }
        // Si el coordinador no llega a dar el archivo, no se ha leído nada: es
        // el mismo fallo, y no hace falta saber cuál fue el suyo.
        var result: Result<Data, Error> = .failure(CocoaError(.fileReadUnknown))
        NSFileCoordinator().coordinate(readingItemAt: url, options: .withoutChanges, error: nil) { actual in
            result = Result { try Self.bounded(actual, limit) }
        }
        return try result.get()
    }

    /// Los primeros `limit` bytes del archivo, o todos si son menos: nunca más
    /// de los que el núcleo va a aceptar. El archivo se cierra al terminar de
    /// leerlo: nadie más conserva su descriptor.
    private static func bounded(_ file: URL, _ limit: Int) throws -> Data {
        guard try file.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile == true else {
            throw CocoaError(.fileReadUnknown)
        }
        return try FileHandle(forReadingFrom: file).read(upToCount: limit) ?? Data()
    }
}

/// El permiso temporal que el sistema da sobre un documento que sirve otro
/// proveedor (Archivos, iCloud). Se pide antes de leerlo y, solo si se dio, se
/// devuelve después: devolver uno que no se dio quitaría el de otro.
struct Scope: Sendable {
    /// Pide el permiso; `false` si no hacía falta o no se dio.
    var enter: @Sendable (URL) -> Bool = { $0.startAccessingSecurityScopedResource() }
    /// Lo devuelve.
    var leave: @Sendable (URL) -> Void = { $0.stopAccessingSecurityScopedResource() }
}

/// Las copias que el sistema deja dentro de la aplicación al entregarle un
/// documento que no puede abrir en su sitio. La aplicación no escribe ningún
/// archivo, así que lo que haya en sus buzones de entrada solo puede ser eso.
struct Copies: Sendable {
    /// Carpetas de la aplicación: un documento entregado que esté dentro de
    /// una es una copia, no el original de la persona.
    let container: [URL]
    /// Buzones de entrada: carpetas donde el sistema deja esas copias.
    let inboxes: [URL]

    /// Las carpetas de esta aplicación: documentos y temporales, con el buzón
    /// de entrada de cada una (`Documents/Inbox` y `tmp/<identificador>-Inbox`).
    static func ofTheApplication(identifier: String? = Bundle.main.bundleIdentifier) -> Copies {
        let manager = FileManager.default
        let documents = manager.urls(for: .documentDirectory, in: .userDomainMask)
        let temporary = manager.temporaryDirectory
        return Copies(
            container: documents + [temporary],
            inboxes: documents.map { $0.appendingPathComponent("Inbox") }
                + (identifier.map { [temporary.appendingPathComponent("\($0)-Inbox")] } ?? []))
    }

    private static func path(_ url: URL) -> String {
        url.standardizedFileURL.resolvingSymlinksInPath().path
    }

    /// Ese documento está dentro de la aplicación: es una copia. Un buzón de
    /// entrada no es una copia, sino donde se dejan.
    func owns(_ url: URL) -> Bool {
        guard url.isFileURL else {
            return false
        }
        let path = Self.path(url)
        return container.contains { path.hasPrefix(Self.path($0) + "/") }
            && !inboxes.contains { Self.path($0) == path }
    }

    /// Borra el documento si es una copia que el sistema dejó en la aplicación.
    func forget(_ url: URL) {
        if owns(url) {
            try? FileManager.default.removeItem(at: url)
        }
    }

    /// Vacía los buzones de entrada, salvo los documentos de `keeping`.
    func sweep(keeping: [URL]) {
        let kept = Set(keeping.filter(\.isFileURL).map(Self.path))
        let manager = FileManager.default
        for inbox in inboxes {
            let left = (try? manager.contentsOfDirectory(at: inbox, includingPropertiesForKeys: nil)) ?? []
            for copy in left where !kept.contains(Self.path(copy)) {
                try? manager.removeItem(at: copy)
            }
        }
    }
}

/// Los documentos del dispositivo: se leen donde están y las copias que deja
/// el sistema no se quedan.
struct DeviceDocuments: Documents {
    let copies: Copies

    func source(_ url: URL) -> Source {
        FileSource(url: url, copies: copies)
    }

    func discard(_ urls: [URL]) {
        urls.forEach(copies.forget)
    }

    func sweep(keeping: [URL]) {
        copies.sweep(keeping: keeping)
    }
}
