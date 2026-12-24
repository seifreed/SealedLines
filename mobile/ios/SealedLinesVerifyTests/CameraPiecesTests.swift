import AVFoundation
import Foundation
import Testing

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
