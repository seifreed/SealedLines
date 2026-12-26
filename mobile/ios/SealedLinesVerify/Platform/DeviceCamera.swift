@preconcurrency import AVFoundation
import UIKit
import os

/// La cámara trasera del dispositivo, tal como la usa la pantalla de lectura.
/// Es de una sola lectura: atiende los avisos del sistema sobre su sesión de
/// captura desde que existe hasta que se suelta, y deja el trabajo con la
/// sesión a `CaptureFeed`.
@MainActor
final class DeviceCamera: Camera {
    private let feed: CaptureFeed
    private let device: AVCaptureDevice?
    /// Avisos del sistema sobre la sesión: un error y una interrupción.
    private var signals: [Subscription]

    /// - Parameters:
    ///   - session: la sesión de captura de esta lectura
    ///   - center: por dónde llegan los avisos del sistema sobre la sesión
    ///   - device: la cámara; `nil` si el dispositivo no tiene ninguna
    init(
        pixelLimit: Int, coreQueue: DispatchQueue, session: AVCaptureSession = AVCaptureSession(),
        center: NotificationCenter = .default, device: AVCaptureDevice? = DeviceCamera.back(),
        listener: CameraListener
    ) {
        let feed = CaptureFeed(session: session, pixelLimit: pixelLimit, coreQueue: coreQueue, listener: listener)
        self.feed = feed
        self.device = device
        signals = [
            Subscription(center: center, name: AVCaptureSession.runtimeErrorNotification, object: feed.session) {
                feed.fail()
            },
            Subscription(
                center: center, name: AVCaptureSession.wasInterruptedNotification, object: feed.session,
                where: CameraSignals.endsReading(interruption:)
            ) {
                feed.fail()
            },
        ]
    }

    /// La cámara trasera o, si no hay, la que haya.
    static func back() -> AVCaptureDevice? {
        AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
            ?? AVCaptureDevice.default(for: .video)
    }

    /// La sesión de captura de esta lectura.
    var session: AVCaptureSession {
        feed.session
    }

    /// Vista con la imagen de esta cámara; `nil` si no hay cámara que enseñar.
    func makePreview() -> UIView? {
        device.map { CameraPreviewView(session: feed.session, device: $0) }
    }

    func start() {
        guard let device else {
            feed.fail()
            return
        }
        feed.start { try? AVCaptureDeviceInput(device: device) }
    }

    func stop() {
        signals = []
        feed.stop()
    }
}

/// Lo que el sistema dice de la cámara, leído para la lectura.
enum CameraSignals {
    /// La sesión de captura se ha interrumpido: la lectura termina con su
    /// aviso, salvo que el motivo sea que la aplicación ha pasado a segundo
    /// plano, que ya la termina por su cuenta y sin aviso. Un motivo que no se
    /// entiende también la termina: seguir esperando escondería el fallo.
    static func endsReading(interruption notice: Notification) -> Bool {
        let reason = (notice.userInfo?[AVCaptureSessionInterruptionReasonKey] as? Int)
            .flatMap(AVCaptureSession.InterruptionReason.init(rawValue:))
        return reason != .videoDeviceNotAvailableInBackground
    }
}

extension CameraPermission {
    /// El permiso que da el sistema. Solo un permiso concedido lo es; todo lo
    /// que no es «todavía sin contestar» está denegado, también lo restringido
    /// por un perfil o por el control parental.
    init(system status: AVAuthorizationStatus) {
        switch status {
        case .authorized: self = .granted
        case .notDetermined: self = .undetermined
        default: self = .denied
        }
    }
}

/// Sesión de captura de una lectura: vista previa y análisis en la misma
/// sesión. Cada imagen se entrega como luminancia (plano Y) y se descarta; nada
/// se guarda. Los códigos no los busca la plataforma: los busca el núcleo en esa
/// luminancia.
///
/// La sesión se configura, se enciende y se apaga en una cola aparte y en
/// orden, de modo que una lectura que se cancela mientras la cámara todavía se
/// está encendiendo la apaga igualmente en cuanto termina de encenderse. La
/// cola es una sola para todas las lecturas: la cámara de la anterior se ha
/// soltado antes de que se encienda la de la siguiente. Las imágenes salen por
/// la cola del núcleo, la misma que serializa sus llamadas.
final class CaptureFeed: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate, @unchecked Sendable {
    let session: AVCaptureSession
    private static let sessionQueue = DispatchQueue(label: "org.sealedlines.verify.camara")
    private let coreQueue: DispatchQueue
    private let pixelLimit: Int
    private let listener: CameraListener
    /// El fallo ya se ha contado: se cuenta una sola vez.
    private let failed = OSAllocatedUnfairLock(initialState: false)

    init(session: AVCaptureSession, pixelLimit: Int, coreQueue: DispatchQueue, listener: CameraListener) {
        self.session = session
        self.pixelLimit = pixelLimit
        self.coreQueue = coreQueue
        self.listener = listener
    }

    /// Enciende la sesión con la entrada que hace `input`, que se llama en la
    /// cola de la sesión; `nil` si la cámara no se puede abrir.
    func start(_ input: @escaping @Sendable () -> AVCaptureInput?) {
        Self.sessionQueue.async { [self] in
            if configure(input()) {
                session.startRunning()
            } else {
                fail()
            }
        }
    }

    /// Deja de capturar y suelta la cámara: la sesión se queda sin entradas ni
    /// salidas. Parar una sesión que no llegó a encenderse no hace nada.
    func stop() {
        Self.sessionQueue.async { [self] in
            session.stopRunning()
            session.outputs.forEach(session.removeOutput)
            session.inputs.forEach(session.removeInput)
        }
    }

    /// Entrada, tamaño y salida de la sesión. `false` si la cámara no sirve.
    private func configure(_ input: AVCaptureInput?) -> Bool {
        session.beginConfiguration()
        defer {
            session.commitConfiguration()
        }
        guard let input, session.canAddInput(input) else {
            return false
        }
        session.addInput(input)
        guard
            let size = CaptureSize.pick(
                pixelLimit: pixelLimit, offered: { session.canSetSessionPreset(Self.preset($0)) })
        else {
            return false
        }
        session.sessionPreset = Self.preset(size)
        let output = AVCaptureVideoDataOutput()
        output.videoSettings = [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
        ]
        // Solo interesa la última imagen: la que llega mientras se analiza otra
        // se descarta, que es lo que la salida hace por omisión.
        output.setSampleBufferDelegate(self, queue: coreQueue)
        guard session.canAddOutput(output) else {
            return false
        }
        session.addOutput(output)
        if session.isMultitaskingCameraAccessSupported {
            // En un iPad con dos aplicaciones a la vista la lectura sigue.
            session.isMultitaskingCameraAccessEnabled = true
        }
        if let camera = (input as? AVCaptureDeviceInput)?.device {
            focusNear(camera)
        }
        return true
    }

    /// Los códigos están en una pantalla cercana: el enfoque continuo empieza por ahí.
    private func focusNear(_ device: AVCaptureDevice) {
        guard (try? device.lockForConfiguration()) != nil else {
            return
        }
        if device.isFocusModeSupported(.continuousAutoFocus) {
            device.focusMode = .continuousAutoFocus
        }
        if device.isAutoFocusRangeRestrictionSupported {
            device.autoFocusRangeRestriction = .near
        }
        device.unlockForConfiguration()
    }

    private static func preset(_ size: CaptureSize) -> AVCaptureSession.Preset {
        switch size {
        case .hd1920x1080: .hd1920x1080
        case .hd1280x720: .hd1280x720
        case .vga640x480: .vga640x480
        case .cif352x288: .cif352x288
        }
    }

    /// La cámara no sirve o ha dejado de servir.
    func fail() {
        let first = failed.withLock { already in
            defer { already = true }
            return !already
        }
        if first {
            listener.unavailable()
        }
    }

    /// Imagen nueva de la cámara. En la cola del núcleo.
    func captureOutput(
        _ output: AVCaptureOutput, didOutput sampleBuffer: CMSampleBuffer, from connection: AVCaptureConnection
    ) {
        if let image = CMSampleBufferGetImageBuffer(sampleBuffer) {
            deliver(image)
        }
    }

    /// Copia la luminancia de la imagen y la entrega.
    func deliver(_ image: CVPixelBuffer) {
        guard CVPixelBufferLockBaseAddress(image, .readOnly) == kCVReturnSuccess else {
            return
        }
        defer {
            CVPixelBufferUnlockBaseAddress(image, .readOnly)
        }
        let width = CVPixelBufferGetWidthOfPlane(image, 0)
        let height = CVPixelBufferGetHeightOfPlane(image, 0)
        guard let plane = CVPixelBufferGetBaseAddressOfPlane(image, 0),
            CaptureSize.fits(width: width, height: height, pixelLimit: pixelLimit),
            let luma = Luma.copy(
                plane: plane, width: width, height: height, stride: CVPixelBufferGetBytesPerRowOfPlane(image, 0))
        else {
            // La cámara entrega un tamaño que el núcleo no admite: ninguna imagen
            // servirá. Se dice, en vez de dejar la lectura buscando para siempre.
            fail()
            return
        }
        listener.frame(width, height, luma)
    }
}

/// Imagen de la cámara en pantalla. La capa conserva la proporción de la imagen
/// y la gira para que se vea derecha con el dispositivo en cualquier posición.
final class CameraPreviewView: UIView {
    private var turn: PreviewTurn?
    private var observation: NSKeyValueObservation?

    override class var layerClass: AnyClass {
        AVCaptureVideoPreviewLayer.self
    }

    private var previewLayer: AVCaptureVideoPreviewLayer? {
        layer as? AVCaptureVideoPreviewLayer
    }

    init(session: AVCaptureSession, device: AVCaptureDevice) {
        super.init(frame: .zero)
        backgroundColor = .black
        let layer = previewLayer
        layer?.videoGravity = .resizeAspect
        layer?.session = session
        let rotation = AVCaptureDevice.RotationCoordinator(device: device, previewLayer: layer)
        let turn = PreviewTurn(
            session: session,
            angle: { rotation.videoRotationAngleForHorizonLevelPreview },
            connection: { layer?.connection })
        self.turn = turn
        observation = rotation.observe(\.videoRotationAngleForHorizonLevelPreview) { [weak turn] _, _ in
            Task { @MainActor in
                turn?.apply()
            }
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        turn?.apply()
    }
}

extension AVCaptureConnection: PreviewConnection {
    func supports(rotation angle: CGFloat) -> Bool {
        isVideoRotationAngleSupported(angle)
    }
}

/// El permiso de cámara del sistema.
struct SystemCameraAccess: CameraAccess {
    func status() -> CameraPermission {
        CameraPermission(system: AVCaptureDevice.authorizationStatus(for: .video))
    }

    func request(_ answer: @escaping @MainActor (Bool) -> Void) {
        AVCaptureDevice.requestAccess(for: .video) { granted in
            Task { @MainActor in
                answer(granted)
            }
        }
    }
}
