import Foundation
import Testing
import os

@testable import SealedLinesVerify

/// Lectura de un documento con archivos de verdad, en una carpeta temporal.
@Suite("Lectura de un documento")
final class FileSourceTests {
    /// Carpeta de la persona: lo que hay en ella no es de la aplicación.
    private let folder: URL
    /// Carpeta que hace de contenedor de la aplicación, con su buzón de entrada.
    private let container: URL
    private let own: URL
    private let copies: Copies

    init() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("pruebas-\(UUID().uuidString)")
        folder = root.appendingPathComponent("persona")
        container = root.appendingPathComponent("aplicacion")
        own = container.appendingPathComponent("Inbox")
        copies = Copies(container: [container], inboxes: [own])
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: own, withIntermediateDirectories: true)
    }

    deinit {
        try? FileManager.default.removeItem(at: folder.deletingLastPathComponent())
    }

    private func exists(_ url: URL) -> Bool {
        FileManager.default.fileExists(atPath: url.path)
    }

    private func file(_ name: String, _ bytes: Data, in parent: URL? = nil) throws -> URL {
        let url = (parent ?? folder).appendingPathComponent(name)
        try bytes.write(to: url)
        return url
    }

    private func source(_ url: URL) -> FileSource {
        FileSource(url: url, copies: copies)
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

    /// Un archivo de varios megabytes se lee entero, de una vez.
    @Test func largeFileIsReadWhole() throws {
        let bytes = Data((0..<5_000_000).map { UInt8(truncatingIfNeeded: $0 &* 31) })
        let url = try file("muy-grande.slines", bytes)

        #expect(try source(url).read(limit: 12 * 1024 * 1024 + 1) == bytes)
        #expect(try source(url).read(limit: 4_999_999) == bytes.prefix(4_999_999))
    }

    /// Lo que se le pide al sistema sobre el permiso temporal de un documento.
    final class Asked: Sendable {
        let log = OSAllocatedUnfairLock(initialState: [String]())

        func scope(grants: Bool) -> Scope {
            Scope(
                enter: { [log] url in
                    log.withLock { $0.append("pide \(url.lastPathComponent)") }
                    return grants
                },
                leave: { [log] url in log.withLock { $0.append("devuelve \(url.lastPathComponent)") } })
        }
    }

    /// Tras la decimotercera auditoría. Un documento de otro proveedor (Archivos,
    /// iCloud) se lee con un permiso temporal del sistema: se pide antes de
    /// leer y se devuelve después, también si la lectura falla.
    @Test func temporaryPermissionOfADocumentIsGivenBackOnceRead() throws {
        let asked = Asked()
        let url = try file("entrega.slines", Data([1, 2, 3]))
        let missing = folder.appendingPathComponent("no-existe.slines")

        #expect(try FileSource(url: url, copies: copies, scope: asked.scope(grants: true)).read(limit: 10).count == 3)
        #expect(asked.log.withLock { $0 } == ["pide entrega.slines", "devuelve entrega.slines"])

        #expect(throws: (any Error).self) {
            try FileSource(url: missing, copies: self.copies, scope: asked.scope(grants: true)).read(limit: 10)
        }
        #expect(asked.log.withLock { $0 }.suffix(2) == ["pide no-existe.slines", "devuelve no-existe.slines"])
    }

    /// El permiso que el sistema no dio no se devuelve: devolverlo quitaría
    /// el de otro. Es lo que pasa con un archivo de la propia aplicación.
    @Test func permissionThatWasNotGivenIsNotGivenBack() throws {
        let asked = Asked()
        let url = try file("entrega.slines", Data([1, 2, 3]))

        #expect(try FileSource(url: url, copies: copies, scope: asked.scope(grants: false)).read(limit: 10).count == 3)

        #expect(asked.log.withLock { $0 } == ["pide entrega.slines"])
    }

    /// Una dirección de red no llega a pedir ningún permiso.
    @Test func remoteAddressAsksForNoPermission() throws {
        let asked = Asked()
        let remote = try #require(URL(string: "https://ejemplo.invalid/entrega.slines"))

        #expect(throws: CocoaError.self) {
            try FileSource(url: remote, copies: self.copies, scope: asked.scope(grants: true)).read(limit: 10)
        }
        #expect(asked.log.withLock { $0 }.isEmpty)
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

    /// Lo que no es un archivo corriente no se abre, tampoco un enlace a uno:
    /// lo entregado es lo que se lee, no aquello a lo que apunte.
    @Test func linkToAFileIsNotFollowed() throws {
        let real = try file("entrega.slines", Data("contenido sintético".utf8))
        let link = folder.appendingPathComponent("enlace.slines")
        try FileManager.default.createSymbolicLink(at: link, withDestinationURL: real)

        #expect(throws: CocoaError.self) {
            try self.source(link).read(limit: 100)
        }
        #expect(try source(real).read(limit: 100) == Data("contenido sintético".utf8))
    }

    /// Una dirección que no es de archivo se rechaza antes de pedirle nada a
    /// nadie: el error es el de la propia comprobación, no el de un intento de
    /// lectura que habría fallado de otra manera.
    @Test(arguments: ["https://example.org/entrega.slines", "data:,hola", "sealedlines://abrir"])
    func onlyLocalFilesAreRead(address: String) throws {
        let url = try #require(URL(string: address))

        let failure = #expect(throws: CocoaError.self) {
            try self.source(url).read(limit: 10)
        }

        #expect(failure?.code == .fileReadUnsupportedScheme)
    }

    @Test func fileThatDoesNotExistFailsAsAReadNotAsAnAddress() {
        let failure = #expect(throws: (any Error).self) {
            try self.source(self.folder.appendingPathComponent("no-existe.slines")).read(limit: 10)
        }

        #expect((failure as? CocoaError)?.code != .fileReadUnsupportedScheme)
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

    @Test func copyThatCouldNotBeReadIsDeletedToo() throws {
        let copy = own.appendingPathComponent("carpeta.slines")
        try FileManager.default.createDirectory(at: copy, withIntermediateDirectories: true)

        #expect(throws: (any Error).self) {
            try self.source(copy).read(limit: 10)
        }

        #expect(!exists(copy))
    }

    // MARK: - Copias que deja el sistema

    @Test func onlyWhatIsInsideTheApplicationIsACopy() throws {
        #expect(copies.owns(own.appendingPathComponent("entrega.slines")))
        #expect(copies.owns(container.appendingPathComponent("suelta.slines")))
        #expect(!copies.owns(folder.appendingPathComponent("entrega.slines")))
        #expect(!copies.owns(container))
        // Una carpeta vecina con el mismo principio de nombre no es la de la aplicación.
        #expect(!copies.owns(container.deletingLastPathComponent().appendingPathComponent("aplicacion-otra/x")))
        #expect(!copies.owns(try #require(URL(string: "https://example.org/aplicacion/Inbox/x"))))
        // Tampoco una dirección remota cuya ruta coincide con la de una copia.
        #expect(!copies.owns(try #require(URL(string: "https://example.org\(own.path)/entrega.slines"))))
    }

    /// Varios documentos entregados a la vez no se comprueban: sus copias se
    /// borran, y un original que está en su sitio se queda.
    @Test func discardingDeletesCopiesAndLeavesOriginalsWhereTheyAre() throws {
        let copy = try file("una.slines", Data([1]), in: own)
        let other = try file("otra.slines", Data([2]), in: own)
        let original = try file("original.slines", Data([3]))

        DeviceDocuments(copies: copies).discard([copy, original, other])

        #expect(!exists(copy) && !exists(other))
        #expect(exists(original))
    }

    /// Copias que quedaron sin leer de un uso anterior: se borran al arrancar,
    /// salvo la que se acaba de entregar.
    @Test func sweepingEmptiesTheInboxExceptWhatWasJustDelivered() throws {
        let old = try file("vieja.slines", Data([1]), in: own)
        let older = own.appendingPathComponent("carpeta-vieja")
        try FileManager.default.createDirectory(at: older, withIntermediateDirectories: true)
        let delivered = try file("nueva.slines", Data([2]), in: own)
        let original = try file("original.slines", Data([3]))
        let outside = try file("fuera-del-buzon.txt", Data([4]), in: container)

        DeviceDocuments(copies: copies).sweep(keeping: [delivered, original])

        #expect(!exists(old) && !exists(older))
        #expect(exists(delivered))
        #expect(exists(original))
        #expect(exists(outside))
        #expect(exists(own))
    }

    @Test func sweepingWithNoInboxDeletesNothing() throws {
        let none = Copies(container: [container], inboxes: [container.appendingPathComponent("no-existe")])
        let inContainer = try file("suelta.slines", Data([1]), in: container)
        let inOtherFolder = try file("otra.slines", Data([2]), in: own)

        none.sweep(keeping: [])

        #expect(exists(inContainer) && exists(inOtherFolder))
        #expect(exists(own) && exists(container))
    }

    @Test func deviceDocumentsReadEachDocumentFromItsOwnAddress() throws {
        let url = try file("entrega.slines", Data([7, 8]))

        #expect(try DeviceDocuments(copies: copies).source(url).read(limit: 10) == Data([7, 8]))
    }

    @Test func foldersTheSystemCopiesIntoAreTheOnesOfTheContainer() {
        let copies = Copies.ofTheApplication(identifier: "org.sealedlines.verify")
        let container = copies.container.map(\.standardizedFileURL.path)
        let inboxes = copies.inboxes.map(\.standardizedFileURL.path)

        #expect(container.contains { $0.hasSuffix("/Documents") })
        #expect(container.contains { $0.contains("/tmp") })
        #expect(inboxes.contains { $0.hasSuffix("/Documents/Inbox") })
        #expect(inboxes.contains { $0.hasSuffix("/tmp/org.sealedlines.verify-Inbox") })
        #expect(inboxes.allSatisfy { copies.owns(URL(fileURLWithPath: $0).appendingPathComponent("x")) })
    }
}
