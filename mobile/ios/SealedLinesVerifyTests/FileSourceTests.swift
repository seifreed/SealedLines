import Foundation
import Testing

@testable import SealedLinesVerify

/// Lectura de un documento con archivos de verdad, en una carpeta temporal.
@Suite("Lectura de un documento")
final class FileSourceTests {
    private let folder: URL
    private let own: URL

    init() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("pruebas-\(UUID().uuidString)")
        own = folder.appendingPathComponent("Inbox")
        try FileManager.default.createDirectory(at: own, withIntermediateDirectories: true)
    }

    deinit {
        try? FileManager.default.removeItem(at: folder)
    }

    private func file(_ name: String, _ bytes: Data, in parent: URL? = nil) throws -> URL {
        let url = (parent ?? folder).appendingPathComponent(name)
        try bytes.write(to: url)
        return url
    }

    private func source(_ url: URL) -> FileSource {
        FileSource(url: url, ownFolders: [own])
    }

    @Test func wholeFileIsReadWhenItIsShorterThanTheLimit() throws {
        let url = try file("entrega.slines", Data([1, 2, 3]))

        #expect(try source(url).read(limit: 10) == Data([1, 2, 3]))
        #expect(try source(url).read(limit: 3) == Data([1, 2, 3]))
    }

    @Test func neverMoreBytesThanTheCoreWillAccept() throws {
        let bytes = Data((0..<200_000).map { UInt8(truncatingIfNeeded: $0) })
        let url = try file("grande.slines", bytes)

        #expect(try source(url).read(limit: 150_001) == bytes.prefix(150_001))
        #expect(try source(url).read(limit: 1) == Data([0]))
        #expect(try source(url).read(limit: 0).isEmpty)
    }

    @Test func emptyFileIsReadAsNoBytes() throws {
        #expect(try source(file("vacio.slines", Data())).read(limit: 10).isEmpty)
    }

    @Test func whatCannotBeReadIsAFailureNotACrash() throws {
        #expect(throws: (any Error).self) {
            try self.source(self.folder.appendingPathComponent("no-existe.slines")).read(limit: 10)
        }
        #expect(throws: (any Error).self) {
            try self.source(self.folder).read(limit: 10)
        }
    }

    @Test func onlyLocalFilesAreRead() throws {
        for address in ["https://example.org/entrega.slines", "data:,hola", "sealedlines://abrir"] {
            let url = try #require(URL(string: address))
            #expect(throws: (any Error).self) {
                try self.source(url).read(limit: 10)
            }
        }
    }

    @Test func documentOpenedInPlaceIsLeftWhereItIs() throws {
        let url = try file("entrega.slines", Data([1]))

        _ = try source(url).read(limit: 10)

        #expect(FileManager.default.fileExists(atPath: url.path))
    }

    /// Nada se guarda: la copia que el sistema deja en la aplicación se borra al leerla.
    @Test func copyLeftInsideTheApplicationIsDeletedOnceRead() throws {
        let url = try file("entrega.slines", Data([1, 2]), in: own)

        #expect(try source(url).read(limit: 10) == Data([1, 2]))

        #expect(!FileManager.default.fileExists(atPath: url.path))
        #expect(FileManager.default.fileExists(atPath: own.path))
    }

    @Test func folderOfTheApplicationItselfIsNeverDeleted() throws {
        #expect(throws: (any Error).self) {
            try self.source(self.own).read(limit: 10)
        }

        #expect(FileManager.default.fileExists(atPath: own.path))
    }

    @Test func foldersTheSystemCopiesIntoAreTheOnesOfTheContainer() {
        let folders = FileSource.containerFolders().map(\.standardizedFileURL.path)

        #expect(folders.contains { $0.hasSuffix("/Documents") })
        #expect(folders.contains { $0.contains("/tmp") })
    }
}
