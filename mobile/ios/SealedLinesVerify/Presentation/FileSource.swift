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
    /// Tamaño de cada lectura parcial.
    private static let chunkBytes = 64 * 1024

    let url: URL
    /// Carpetas de la aplicación en las que el sistema deja copias.
    let ownFolders: [URL]

    init(url: URL, ownFolders: [URL] = FileSource.containerFolders()) {
        self.url = url
        self.ownFolders = ownFolders
    }

    func read(limit: Int) throws -> Data {
        // Solo se lee un archivo local: nunca una dirección de red.
        guard url.isFileURL else {
            throw CocoaError(.fileReadUnsupportedScheme)
        }
        let scoped = url.startAccessingSecurityScopedResource()
        defer {
            if scoped {
                url.stopAccessingSecurityScopedResource()
            }
            forgetCopy()
        }
        var result: Result<Data, Error> = .failure(CocoaError(.fileReadUnknown))
        var failure: NSError?
        NSFileCoordinator().coordinate(readingItemAt: url, options: .withoutChanges, error: &failure) { actual in
            result = Result { try Self.bounded(actual, limit) }
        }
        if let failure {
            throw failure
        }
        return try result.get()
    }

    /// Los primeros `limit` bytes del archivo, o todos si son menos: nunca más
    /// de los que el núcleo va a aceptar.
    private static func bounded(_ file: URL, _ limit: Int) throws -> Data {
        guard try file.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile == true else {
            throw CocoaError(.fileReadUnknown)
        }
        let handle = try FileHandle(forReadingFrom: file)
        defer {
            try? handle.close()
        }
        var bytes = Data()
        while bytes.count < limit {
            guard let chunk = try handle.read(upToCount: min(chunkBytes, limit - bytes.count)), !chunk.isEmpty
            else {
                break
            }
            bytes.append(chunk)
        }
        return bytes
    }

    /// Borra el archivo si es una copia que el sistema dejó en la aplicación.
    private func forgetCopy() {
        let path = url.standardizedFileURL.resolvingSymlinksInPath().path
        let own = ownFolders.contains { folder in
            path.hasPrefix(folder.standardizedFileURL.resolvingSymlinksInPath().path + "/")
        }
        if own {
            try? FileManager.default.removeItem(at: url)
        }
    }

    /// Documentos (con su buzón de entrada) y temporales de la aplicación.
    static func containerFolders() -> [URL] {
        let manager = FileManager.default
        return manager.urls(for: .documentDirectory, in: .userDomainMask) + [manager.temporaryDirectory]
    }
}
