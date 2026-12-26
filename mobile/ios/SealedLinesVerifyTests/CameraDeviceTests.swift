@preconcurrency import AVFoundation
import Foundation
import Testing
import UIKit
import os

@testable import SealedLinesVerify

/// Enfoque de pega: anota, en orden, lo que se le pide. Lo que admite se le
/// puede negar, que es lo que hace una cámara de foco fijo, y su configuración
/// se puede negar también, que es lo que pasa si otra aplicación la tiene.
final class FakeLens: Lens, @unchecked Sendable {
    enum Step: Equatable, Sendable {
        case lock, unlock
        case focus(AVCaptureDevice.FocusMode)
        case restriction(AVCaptureDevice.AutoFocusRangeRestriction)
    }

    struct Locked: Error {}

    struct Script: Sendable {
        var steps: [Step] = []
        var locks = true
        var focuses = true
        var restricts = true
        /// Modos de enfoque por los que se ha preguntado.
        var asked: [AVCaptureDevice.FocusMode] = []
    }

    let script = OSAllocatedUnfairLock(initialState: Script())

    var steps: [Step] {
        script.withLock { $0.steps }
    }

    func lockForConfiguration() throws {
        guard script.withLock({ $0.locks }) else {
            throw Locked()
        }
        script.withLock { $0.steps.append(.lock) }
    }

    func unlockForConfiguration() {
        script.withLock { $0.steps.append(.unlock) }
    }

    func isFocusModeSupported(_ focusMode: AVCaptureDevice.FocusMode) -> Bool {
        script.withLock {
            $0.asked.append(focusMode)
            return $0.focuses
        }
    }

    var focusMode: AVCaptureDevice.FocusMode {
        get { .locked }
        set { script.withLock { $0.steps.append(.focus(newValue)) } }
    }

    var isAutoFocusRangeRestrictionSupported: Bool {
        script.withLock { $0.restricts }
    }

    var autoFocusRangeRestriction: AVCaptureDevice.AutoFocusRangeRestriction {
        get { .none }
        set { script.withLock { $0.steps.append(.restriction(newValue)) } }
    }
}

/// Espera a lo que ocurre en otra cola: la de la sesión de captura o el hilo
/// principal. Se queda en el hilo de quien la llama.
func eventually(
    _ what: Comment, isolation: isolated (any Actor)? = #isolation, _ done: () -> Bool
) async throws {
    for _ in 0..<500 where !done() {
        try await Task.sleep(for: .milliseconds(10))
    }
    try #require(done(), what)
}

extension CaptureTests {
    /// Tras la decimotercera auditoría. El enfoque es de la cámara, que el simulador no
    /// tiene, pero lo que la lectura le pide no: se le pide a un enfoque de pega,
    /// con una entrada de metadatos para que la sesión se configure.
    @Suite("Enfoque de la cámara")
    struct FocusTests {
        private let received = Received()
        private let session = ScriptedSession()
        private let lens = FakeLens()

        private func start() async throws {
            let feed = CaptureFeed(
                session: session, pixelLimit: FakeEngine.pixelLimit,
                coreQueue: DispatchQueue(label: "org.sealedlines.verify.prueba"), listener: received.listener)
            feed.start(opening(try MetadataInput.make(), lens: lens))
            try await eventually("La sesión no terminó de configurarse a tiempo") { session.isRunning }
        }

        /// Los códigos están en una pantalla cercana: enfoque continuo y de cerca,
        /// con la configuración de la cámara tomada antes y devuelta después.
        @Test func cameraThatAdmitsItFocusesContinuouslyAndNear() async throws {
            try await start()

            #expect(lens.steps == [.lock, .focus(.continuousAutoFocus), .restriction(.near), .unlock])
            #expect(lens.script.withLock { $0.asked } == [.continuousAutoFocus])
            #expect(received.failures == 0)
        }

        /// Lo que una cámara admite de las dos cosas que se le piden.
        struct Admits: Sendable, CustomTestStringConvertible {
            let focus: Bool
            let restriction: Bool

            var testDescription: String {
                "enfoque continuo: \(focus), de cerca: \(restriction)"
            }

            static let all = [
                Admits(focus: true, restriction: false), Admits(focus: false, restriction: true),
                Admits(focus: false, restriction: false),
            ]
        }

        /// Pedirle a una cámara un enfoque que no admite es un error del sistema:
        /// solo se le pide lo que admite, y la lectura sigue con lo que tenga.
        @Test(arguments: Admits.all)
        func cameraIsOnlyAskedForTheFocusItAdmits(admits: Admits) async throws {
            lens.script.withLock {
                $0.focuses = admits.focus
                $0.restricts = admits.restriction
            }

            try await start()

            let asked: [FakeLens.Step] =
                (admits.focus ? [.focus(.continuousAutoFocus)] : []) + (admits.restriction ? [.restriction(.near)] : [])
            #expect(lens.steps == [.lock] + asked + [.unlock])
            #expect(received.failures == 0)
        }

        /// Sin su configuración no se le toca nada, ni se devuelve lo que no se
        /// tomó; la lectura sigue con el enfoque que tenga.
        @Test func cameraWhoseConfigurationCannotBeTakenIsLeftAsItIs() async throws {
            lens.script.withLock { $0.locks = false }

            try await start()

            #expect(lens.steps.isEmpty)
            #expect(session.steps == [.begin, .input, .output, .commit, .start])
            #expect(received.failures == 0)
        }
    }
}

extension CaptureTests {
    /// Tras la decimotercera auditoría. La cámara del dispositivo con un dispositivo de
    /// pega: lo que hace con él al empezar la lectura y al enseñar su imagen. Sin
    /// dispositivo está en `DeviceCameraTests`.
    @MainActor
    @Suite("Cámara del dispositivo, con dispositivo")
    struct DeviceCameraWithADeviceTests {
        /// Lo que se le ha pedido al dispositivo.
        final class Asked: Sendable {
            let opened = OSAllocatedUnfairLock(initialState: 0)
            let previewed = OSAllocatedUnfairLock(initialState: [ObjectIdentifier]())
        }

        private let received = Received()
        private let session = ScriptedSession()
        private let asked = Asked()
        private let image = UIView()

        private func camera(input: AVCaptureInput?) -> DeviceCamera {
            let open = opening(input)
            let device = DeviceCamera.Device(
                open: { [asked] in
                    asked.opened.withLock { $0 += 1 }
                    return open()
                },
                preview: { [asked, image] session in
                    asked.previewed.withLock { $0.append(ObjectIdentifier(session)) }
                    return image
                })
            return DeviceCamera(
                pixelLimit: FakeEngine.pixelLimit, coreQueue: DispatchQueue(label: "org.sealedlines.verify.prueba"),
                session: session, center: NotificationCenter(), device: device, listener: received.listener)
        }

        @Test func readingThatStartsOpensTheCameraOnceForItsSessionAndStartsIt() async throws {
            let input = try MetadataInput.make()
            let camera = camera(input: input)
            #expect(asked.opened.withLock { $0 } == 0)

            camera.start()
            try await eventually("La sesión no terminó de configurarse a tiempo") { session.isRunning }

            #expect(asked.opened.withLock { $0 } == 1)
            #expect(session.inputs == [input])
            #expect(session.steps == [.begin, .input, .output, .commit, .start])
            #expect(received.failures == 0)
        }

        @Test func cameraThatCannotBeOpenedSaysSoAndIsNeverStarted() async throws {
            let camera = camera(input: nil)

            camera.start()
            try await eventually("La cámara no dijo a tiempo que no se puede usar") { received.failures > 0 }

            #expect(asked.opened.withLock { $0 } == 1)
            #expect(received.failures == 1)
            #expect(!session.isRunning)
        }

        /// La imagen en pantalla es la del dispositivo, para la sesión de esta lectura.
        @Test func imageOnScreenIsTheOneOfTheDeviceForTheSessionOfTheReading() throws {
            let camera = camera(input: nil)

            let preview = try #require(camera.makePreview())

            #expect(preview === image)
            #expect(asked.previewed.withLock { $0 } == [ObjectIdentifier(camera.session)])
            #expect(camera.session === session)
        }
    }
}

/// Quien sabe cuánto girar la imagen, de pega: dice un ángulo, avisa cuando
/// cambia y cuenta las veces que se le pregunta, que son las veces que la
/// imagen se intenta girar.
final class FakeRotation: NSObject {
    private var stored: CGFloat = 0
    private(set) var asked = 0

    @objc dynamic var angle: CGFloat {
        get {
            asked += 1
            return stored
        }
        set { stored = newValue }
    }
}

extension CaptureTests {
    /// Tras la decimotercera auditoría. La vista con la imagen de la cámara, con una sesión
    /// sin cámara: su capa es la de vista previa del sistema, y lo que hace con
    /// ella y con el giro se ve sin que haya imagen.
    @MainActor
    @Suite("Imagen de la cámara en pantalla")
    struct CameraPreviewViewTests {
        private let session = AVCaptureSession()
        private let rotation = FakeRotation()

        /// La vista y la capa que se le dio a quien sabe el giro.
        private func view() -> (view: CameraPreviewView, layer: AVCaptureVideoPreviewLayer?) {
            var given: AVCaptureVideoPreviewLayer?
            let view = CameraPreviewView(session: session, angle: \FakeRotation.angle) { [rotation] layer in
                given = layer
                return rotation
            }
            return (view, given)
        }

        /// Fondo negro mientras no llega la imagen, que se ve entera, sin
        /// recortar, y es la de la sesión de la lectura.
        @Test func itShowsTheWholeImageOfTheSessionOverBlack() throws {
            let (view, given) = view()

            let layer = try #require(view.layer as? AVCaptureVideoPreviewLayer)
            #expect(view.backgroundColor == .black)
            #expect(layer.videoGravity == .resizeAspect)
            #expect(layer.session === session)
            // El giro se calcula para esta misma capa.
            #expect(given === layer)
        }

        /// La imagen se gira al montar la vista, cada vez que el dispositivo
        /// cambia de posición y cada vez que la vista se recoloca.
        @Test func imageIsTurnedWhenMountedWhenTheAngleChangesAndWhenLaidOut() async throws {
            let (view, _) = view()
            let mounted = rotation.asked
            #expect(mounted > 0)

            rotation.angle = 90
            try await eventually("El cambio de ángulo no giró la imagen") { rotation.asked > mounted }
            let turned = rotation.asked

            view.setNeedsLayout()
            view.layoutIfNeeded()
            #expect(rotation.asked > turned)
        }

        /// Soltada la vista, un cambio de ángulo ya no gira nada.
        @Test func viewAlreadyReleasedNoLongerFollowsTheAngle() async throws {
            var view: CameraPreviewView? = view().view
            try #require(view != nil)
            view = nil
            let before = rotation.asked

            rotation.angle = 180
            try await Task.sleep(for: .milliseconds(100))

            #expect(rotation.asked == before)
        }

        /// Recolocarse sigue colocando lo que tenga dentro.
        @Test func layingItOutStillLaysOutWhatItHolds() {
            let (view, _) = view()
            view.frame = CGRect(x: 0, y: 0, width: 120, height: 80)
            let inside = UIView()
            inside.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(inside)
            NSLayoutConstraint.activate([
                inside.leadingAnchor.constraint(equalTo: view.leadingAnchor),
                inside.trailingAnchor.constraint(equalTo: view.trailingAnchor),
                inside.topAnchor.constraint(equalTo: view.topAnchor),
                inside.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            ])

            view.setNeedsLayout()
            view.layoutIfNeeded()

            #expect(inside.frame == view.bounds)
        }
    }
}

/// Tras la decimotercera auditoría. La pregunta del permiso la hace el sistema, que en
/// las pruebas no hay quien conteste; lo que se hace con la respuesta, que
/// llega en cualquier hilo, sí se prueba.
@MainActor
@Suite("Permiso de cámara del sistema")
struct SystemCameraAccessTests {
    /// Lo que llega a la pantalla.
    final class Answered {
        var values: [Bool] = []
        var onMain: [Bool] = []
    }

    @Test(arguments: [true, false])
    func answerOfThePersonReachesTheScreenOnceOnTheMainThread(granted: Bool) async throws {
        let answered = Answered()
        let access = SystemCameraAccess(ask: { answer in
            DispatchQueue.global().async { answer(granted) }
        })

        access.request { value in
            answered.values.append(value)
            answered.onMain.append(Thread.isMainThread)
        }
        try await eventually("La respuesta no llegó a la pantalla") { !answered.values.isEmpty }
        try await Task.sleep(for: .milliseconds(50))

        #expect(answered.values == [granted])
        #expect(answered.onMain == [true])
    }

    /// Sin respuesta de la persona, la pantalla no recibe ninguna.
    @Test func noAnswerOfThePersonIsNoAnswerForTheScreen() async throws {
        let answered = Answered()

        SystemCameraAccess(ask: { _ in }).request { answered.values.append($0) }
        try await Task.sleep(for: .milliseconds(50))

        #expect(answered.values.isEmpty)
    }
}
