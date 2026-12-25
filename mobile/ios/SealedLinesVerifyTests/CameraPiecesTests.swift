import AVFoundation
import Foundation
import Testing
import os

@testable import SealedLinesVerify

/// La copia de la luminancia, con planos escritos a mano: en un teléfono las
/// filas del plano llevan relleno al final y en el simulador no hay cámara que
/// lo enseñe.
@Suite("Luminancia de una imagen")
struct LumaTests {
    /// Un plano de `height` filas de `stride` bytes: en cada una, `width`
    /// bytes de imagen (fila y columna) y el resto, relleno con 0xEE.
    private func plane(width: Int, height: Int, stride: Int) -> [UInt8] {
        (0..<height).flatMap { row in
            (0..<stride).map { column in column < width ? UInt8(row * 16 + column) : 0xEE }
        }
    }

    private func copy(_ plane: [UInt8], width: Int, height: Int, stride: Int) -> Data? {
        plane.withUnsafeBytes { bytes in
            bytes.baseAddress.flatMap { Luma.copy(plane: $0, width: width, height: height, stride: stride) }
        }
    }

    @Test func rowsWiderThanTheImageAreCopiedWithoutTheirPadding() throws {
        let luma = try #require(copy(plane(width: 3, height: 4, stride: 8), width: 3, height: 4, stride: 8))

        #expect(Array(luma) == [0, 1, 2, 16, 17, 18, 32, 33, 34, 48, 49, 50])
        #expect(!luma.contains(0xEE))
    }

    @Test func rowsAsWideAsTheImageAreCopiedAsTheyAre() throws {
        let plane = plane(width: 4, height: 3, stride: 4)

        #expect(try #require(copy(plane, width: 4, height: 3, stride: 4)) == Data(plane))
    }

    /// El último byte que se lee es el último de imagen de la última fila: el
    /// plano no tiene por qué traer relleno detrás.
    @Test func lastRowNeedsNoPaddingBehindIt() throws {
        let whole = plane(width: 3, height: 2, stride: 5)
        let short = Array(whole.prefix(5 + 3))

        #expect(try #require(copy(short, width: 3, height: 2, stride: 5)) == Data([0, 1, 2, 16, 17, 18]))
    }

    @Test func oneSinglePixelIsAnImage() throws {
        #expect(try #require(copy([7], width: 1, height: 1, stride: 1)) == Data([7]))
    }

    @Test func measuresThatAreNotThoseOfAnImageGiveNothing() {
        let plane = plane(width: 4, height: 4, stride: 4)

        #expect(copy(plane, width: 4, height: 4, stride: 3) == nil)
        #expect(copy(plane, width: 0, height: 4, stride: 4) == nil)
        #expect(copy(plane, width: 4, height: 0, stride: 4) == nil)
        #expect(copy(plane, width: -1, height: 4, stride: 4) == nil)
        #expect(copy(plane, width: 4, height: -1, stride: 4) == nil)
    }
}

/// Conexión de pega: anota el ángulo que se le pone.
@MainActor
final class FakeConnection: PreviewConnection {
    var supported: Set<CGFloat> = [0, 90, 180, 270]
    var videoRotationAngle: CGFloat = 0

    func supports(rotation angle: CGFloat) -> Bool {
        supported.contains(angle)
    }
}

/// El giro de la vista previa sin cámara: una sesión de captura sin entradas,
/// que el simulador sí deja crear, y sus avisos enviados a mano.
@MainActor
@Suite("Giro de la vista previa")
struct PreviewTurnTests {
    /// Lo que la vista previa tiene en cada momento.
    @MainActor
    final class Preview {
        var angle: CGFloat? = 90
        var connection: FakeConnection?
    }

    private let center = NotificationCenter()
    private let session = AVCaptureSession()
    private let preview = Preview()

    private func turn() -> PreviewTurn {
        PreviewTurn(
            session: session, center: center, angle: { [preview] in preview.angle },
            connection: { [preview] in preview.connection })
    }

    private func sessionStarts(_ session: AVCaptureSession) {
        center.post(name: AVCaptureSession.didStartRunningNotification, object: session)
    }

    /// Hallazgo B4 de la novena auditoría: lectura abierta con el teléfono ya
    /// apaisado y quieto. La conexión aparece después de montar la vista y
    /// nada más cambia.
    @Test func connectionThatAppearsWhenTheSessionStartsIsTurnedWithThePhoneStill() {
        let turn = turn()
        let connection = FakeConnection()
        preview.connection = connection
        #expect(connection.videoRotationAngle == 0)

        sessionStarts(session)

        #expect(connection.videoRotationAngle == 90)
        _ = turn
    }

    @Test func connectionThatAlreadyExistsIsTurnedAtOnce() {
        let connection = FakeConnection()
        preview.connection = connection

        let turn = turn()

        #expect(connection.videoRotationAngle == 90)
        _ = turn
    }

    @Test func turningThePhoneTurnsTheImage() {
        let connection = FakeConnection()
        preview.connection = connection
        let turn = turn()

        preview.angle = 180
        turn.apply()

        #expect(connection.videoRotationAngle == 180)
    }

    @Test func startOfAnotherSessionTurnsNothing() {
        let turn = turn()
        let connection = FakeConnection()
        preview.connection = connection

        sessionStarts(AVCaptureSession())

        #expect(connection.videoRotationAngle == 0)
        _ = turn
    }

    @Test func angleTheConnectionDoesNotAdmitIsNotSet() {
        let connection = FakeConnection()
        connection.supported = [0]
        preview.connection = connection

        let turn = turn()
        sessionStarts(session)

        #expect(connection.videoRotationAngle == 0)
        _ = turn
    }

    @Test func withoutAnAngleOrWithoutAConnectionNothingHappens() {
        let turn = turn()
        sessionStarts(session)
        let connection = FakeConnection()
        preview.connection = connection
        preview.angle = nil

        sessionStarts(session)

        #expect(connection.videoRotationAngle == 0)
        _ = turn
    }

    /// La sesión no retiene la vista previa: al soltarla deja de girar nada.
    /// Que el aviso se da de baja lo prueba `SubscriptionTests`.
    @Test func previewThatIsGoneIsNotKeptAliveNorTurnedByTheSession() {
        var turn: PreviewTurn? = turn()
        let connection = FakeConnection()
        preview.connection = connection
        #expect(turn != nil)

        turn = nil
        sessionStarts(session)

        #expect(connection.videoRotationAngle == 0)
    }
}

/// Un aviso del sistema, con un centro de avisos propio y enviado a mano.
@MainActor
@Suite("Aviso que se da de baja")
struct SubscriptionTests {
    @MainActor
    final class Count {
        var value = 0
    }

    private let center = NotificationCenter()
    private let name = Notification.Name("org.sealedlines.verify.prueba")
    private let sender = NSObject()
    private let count = Count()

    private func subscription() -> Subscription {
        Subscription(center: center, name: name, object: sender) { [count] in count.value += 1 }
    }

    @Test func itIsReceivedWhileTheReferenceIsHeldAndOnlyFromItsObject() {
        let held = subscription()

        center.post(name: name, object: sender)
        #expect(count.value == 1)
        center.post(name: name, object: NSObject())
        center.post(name: Notification.Name("otro"), object: sender)
        #expect(count.value == 1)
        center.post(name: name, object: sender)
        #expect(count.value == 2)
        withExtendedLifetime(held) {}
    }

    /// Lo que no se acepta por lo que trae no se atiende.
    @Test func noticeThatIsNotAcceptedIsNotReceived() {
        let accepted: @Sendable (Notification) -> Bool = { $0.userInfo?["vale"] as? Bool == true }
        let held = Subscription(center: center, name: name, object: sender, where: accepted) { [count] in
            count.value += 1
        }

        center.post(name: name, object: sender)
        center.post(name: name, object: sender, userInfo: ["vale": false])
        #expect(count.value == 0)
        center.post(name: name, object: sender, userInfo: ["vale": true])
        #expect(count.value == 1)
        withExtendedLifetime(held) {}
    }

    /// El cierre no depende de quien se suscribió, así que solo la baja
    /// explica que deje de recibirse.
    @Test func releasingTheReferenceUnsubscribesFromTheCenter() {
        var held: Subscription? = subscription()
        center.post(name: name, object: sender)
        #expect(count.value == 1 && held != nil)

        held = nil
        center.post(name: name, object: sender)

        #expect(count.value == 1)
    }
}

/// Lo que el sistema dice de la cámara: qué interrupción termina la lectura
/// con aviso y qué permiso hay. En el simulador no hay cámara que lo provoque.
@Suite("Avisos y permiso de la cámara")
struct CameraSignalsTests {
    private func interruption(_ reason: Any?) -> Notification {
        Notification(
            name: AVCaptureSession.wasInterruptedNotification, object: nil,
            userInfo: reason.map { [AVCaptureSessionInterruptionReasonKey: $0] })
    }

    /// Pasar a segundo plano ya termina la lectura por su cuenta, sin aviso.
    @Test func goingToTheBackgroundDoesNotEndTheReadingWithANotice() {
        let background = AVCaptureSession.InterruptionReason.videoDeviceNotAvailableInBackground

        #expect(!CameraSignals.endsReading(interruption: interruption(background.rawValue)))
        #expect(!CameraSignals.endsReading(interruption: interruption(NSNumber(value: background.rawValue))))
    }

    @Test(arguments: [
        AVCaptureSession.InterruptionReason.audioDeviceInUseByAnotherClient, .videoDeviceInUseByAnotherClient,
        .videoDeviceNotAvailableWithMultipleForegroundApps, .videoDeviceNotAvailableDueToSystemPressure,
    ])
    func anyOtherInterruptionEndsTheReadingWithItsNotice(reason: AVCaptureSession.InterruptionReason) {
        #expect(CameraSignals.endsReading(interruption: interruption(reason.rawValue)))
    }

    /// Lo que no se entiende no deja la lectura esperando para siempre.
    @Test func interruptionWithoutAReasonOrWithOneThatIsNotUnderstoodEndsTheReading() {
        #expect(CameraSignals.endsReading(interruption: interruption(nil)))
        #expect(CameraSignals.endsReading(interruption: interruption("segundo plano")))
        #expect(CameraSignals.endsReading(interruption: interruption(987_654)))
    }

    @Test(arguments: [
        (AVAuthorizationStatus.authorized, CameraPermission.granted), (.notDetermined, .undetermined),
        (.denied, .denied), (.restricted, .denied),
    ])
    func permissionOfTheSystemIsReadAsGrantedOnlyWhenItIs(status: AVAuthorizationStatus, permission: CameraPermission) {
        #expect(CameraPermission(system: status) == permission)
    }
}

/// Lo que una cámara entrega a la pantalla, anotado desde cualquier hilo.
final class Received: Sendable {
    struct Frame: Equatable {
        let width: Int
        let height: Int
        let luma: Data
    }

    private let state = OSAllocatedUnfairLock(initialState: (frames: [Frame](), failures: 0))

    var frames: [Frame] {
        state.withLock { $0.frames }
    }

    /// Veces que la cámara ha dicho que no se puede usar.
    var failures: Int {
        state.withLock { $0.failures }
    }

    var listener: CameraListener {
        CameraListener(
            frame: { [state] width, height, luma in
                state.withLock { $0.frames.append(Frame(width: width, height: height, luma: luma)) }
            },
            unavailable: { [state] in state.withLock { $0.failures += 1 } })
    }
}

/// Sesión de captura que está capturando sin cámara: en el simulador, parar
/// una sesión de verdad con una salida y sin entrada tarda quince segundos.
/// Todo lo demás es la sesión del sistema.
final class RunningSession: AVCaptureSession, @unchecked Sendable {
    private let capturing = OSAllocatedUnfairLock(initialState: true)

    override var isRunning: Bool {
        capturing.withLock { $0 }
    }

    override func stopRunning() {
        capturing.withLock { $0 = false }
    }
}

/// Undécima auditoría, menor 1. La cámara del dispositivo sin dispositivo, que
/// es lo que hay en el simulador: su sesión de captura existe igual, y los
/// avisos del sistema sobre ella se envían a mano por un centro propio.
@MainActor
@Suite("Avisos de la sesión de la cámara")
struct DeviceCameraTests {
    private let center = NotificationCenter()
    private let received = Received()

    private func camera() -> DeviceCamera {
        DeviceCamera(
            pixelLimit: FakeEngine.pixelLimit, coreQueue: DispatchQueue(label: "org.sealedlines.verify.prueba"),
            center: center, device: nil, listener: received.listener)
    }

    /// La sesión se suelta en su propia cola: se espera a que lo haya hecho.
    private func eventually(_ done: () -> Bool) async throws {
        for _ in 0..<500 where !done() {
            try await Task.sleep(for: .milliseconds(10))
        }
        try #require(done(), "La sesión no se soltó a tiempo")
    }

    private func interrupt(_ session: AVCaptureSession, _ reason: AVCaptureSession.InterruptionReason) {
        center.post(
            name: AVCaptureSession.wasInterruptedNotification, object: session,
            userInfo: [AVCaptureSessionInterruptionReasonKey: reason.rawValue])
    }

    @Test func errorOfItsSessionSaysTheCameraCannotBeUsed() {
        let camera = camera()
        #expect(received.failures == 0)

        center.post(name: AVCaptureSession.runtimeErrorNotification, object: camera.session)

        #expect(received.failures == 1)
    }

    @Test func interruptionOfItsSessionSaysTheCameraCannotBeUsed() {
        let camera = camera()

        interrupt(camera.session, .videoDeviceInUseByAnotherClient)

        #expect(received.failures == 1)
    }

    /// Pasar a segundo plano ya termina la lectura por su cuenta, sin aviso.
    @Test func interruptionByGoingToTheBackgroundSaysNothing() {
        let camera = camera()

        interrupt(camera.session, .videoDeviceNotAvailableInBackground)

        #expect(received.failures == 0)
    }

    @Test func noticesAboutAnotherSessionSayNothing() {
        let camera = camera()
        let other = AVCaptureSession()

        center.post(name: AVCaptureSession.runtimeErrorNotification, object: other)
        interrupt(other, .videoDeviceInUseByAnotherClient)

        #expect(received.failures == 0)
        withExtendedLifetime(camera) {}
    }

    @Test func cameraAlreadyReleasedNoLongerListensToItsSession() {
        let camera = camera()

        camera.stop()
        center.post(name: AVCaptureSession.runtimeErrorNotification, object: camera.session)
        interrupt(camera.session, .videoDeviceInUseByAnotherClient)

        #expect(received.failures == 0)
    }

    /// Duodécima auditoría, menor 1. Soltar la cámara la suelta: la sesión deja
    /// de capturar y se queda sin entradas ni salidas. Sin dispositivo, la
    /// sesión se llena a mano con una salida de vídeo y una entrada de
    /// metadatos, que no necesita cámara.
    @Test func releasedCameraStopsItsSessionAndEmptiesIt() async throws {
        let session = RunningSession()
        let camera = DeviceCamera(
            pixelLimit: FakeEngine.pixelLimit, coreQueue: DispatchQueue(label: "org.sealedlines.verify.prueba"),
            session: session, center: center, device: nil, listener: received.listener)
        let output = AVCaptureVideoDataOutput()
        try #require(session.canAddOutput(output))
        session.addOutput(output)
        var format: CMFormatDescription?
        CMMetadataFormatDescriptionCreateWithMetadataSpecifications(
            allocator: nil, metadataType: kCMMetadataFormatType_Boxed,
            metadataSpecifications: [
                [
                    kCMMetadataFormatDescriptionMetadataSpecificationKey_Identifier: "mdta/org.sealedlines.prueba",
                    kCMMetadataFormatDescriptionMetadataSpecificationKey_DataType: kCMMetadataBaseDataType_UTF8,
                ]
            ] as CFArray, formatDescriptionOut: &format)
        let input = AVCaptureMetadataInput(formatDescription: try #require(format), clock: CMClockGetHostTimeClock())
        try #require(session.canAddInput(input))
        session.addInput(input)
        try #require(session.isRunning)

        camera.stop()

        try await eventually { !session.isRunning && session.outputs.isEmpty && session.inputs.isEmpty }
        #expect(received.failures == 0)
    }

    @Test func deviceWithoutACameraSaysSoWhenTheReadingStarts() {
        let camera = camera()
        #expect(camera.makePreview() == nil)

        camera.start()

        #expect(received.failures == 1)
    }

    /// Un fallo detrás de otro es el mismo final de la lectura: se dice una vez.
    @Test func severalFailuresAreSaidOnce() {
        let camera = camera()

        camera.start()
        center.post(name: AVCaptureSession.runtimeErrorNotification, object: camera.session)
        interrupt(camera.session, .videoDeviceInUseByAnotherClient)

        #expect(received.failures == 1)
    }
}

/// Undécima auditoría, menor 1. Lo que la sesión hace con cada imagen, con
/// imágenes escritas a mano en el formato que se le pide a la cámara.
@Suite("Imagen de la cámara")
struct CaptureFeedTests {
    private let received = Received()

    private func feed(pixelLimit: Int) -> CaptureFeed {
        CaptureFeed(
            session: AVCaptureSession(), pixelLimit: pixelLimit,
            coreQueue: DispatchQueue(label: "org.sealedlines.verify.prueba"),
            listener: received.listener)
    }

    /// Una imagen con la luminancia de cada punto escrita con su fila y su columna.
    private func image(width: Int, height: Int) throws -> CVPixelBuffer {
        var made: CVPixelBuffer?
        let status = CVPixelBufferCreate(
            kCFAllocatorDefault, width, height, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange, nil, &made)
        try #require(status == kCVReturnSuccess)
        let image = try #require(made)
        try #require(CVPixelBufferLockBaseAddress(image, []) == kCVReturnSuccess)
        defer { CVPixelBufferUnlockBaseAddress(image, []) }
        let plane = try #require(CVPixelBufferGetBaseAddressOfPlane(image, 0))
        let stride = CVPixelBufferGetBytesPerRowOfPlane(image, 0)
        for row in 0..<height {
            for column in 0..<width {
                plane.storeBytes(of: UInt8(row * 16 + column), toByteOffset: row * stride + column, as: UInt8.self)
            }
        }
        return image
    }

    @Test func imageTheCoreAdmitsIsDeliveredAsItsLuminance() throws {
        let feed = feed(pixelLimit: 8)

        feed.deliver(try image(width: 4, height: 2))

        #expect(received.frames == [.init(width: 4, height: 2, luma: Data([0, 1, 2, 3, 16, 17, 18, 19]))])
        #expect(received.failures == 0)
    }

    /// La cámara entrega un tamaño que el núcleo no admite: ninguna imagen
    /// servirá, y la lectura no se queda buscando para siempre.
    @Test func imageLargerThanTheCoreAdmitsEndsTheReadingInsteadOfBeingDelivered() throws {
        let feed = feed(pixelLimit: 7)

        feed.deliver(try image(width: 4, height: 2))

        #expect(received.frames.isEmpty)
        #expect(received.failures == 1)

        feed.deliver(try image(width: 4, height: 2))
        #expect(received.frames.isEmpty)
        #expect(received.failures == 1)
    }
}
