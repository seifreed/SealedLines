@preconcurrency import AVFoundation
import UIKit
import os

/// La cámara trasera del dispositivo, tal como la usa la pantalla de lectura.
/// Es de una sola lectura: atiende los avisos del sistema sobre su sesión de
/// captura desde que existe hasta que se suelta, y deja el trabajo con la
/// sesión a `CaptureFeed`.
@MainActor
final class DeviceCamera: Camera {
    /// Una cámara del dispositivo, por lo que una lectura hace con ella:
    /// abrirla para su sesión y enseñar su imagen.
    struct Device: Sendable {
        /// Abre la cámara; `nil` si no se puede. Se llama en la cola de la sesión.
        let open: @Sendable () -> CaptureFeed.OpenCamera?
        /// La vista con su imagen, para esa sesión.
        let preview: @MainActor @Sendable (AVCaptureSession) -> UIView
    }

    private let feed: CaptureFeed
    private let device: Device?
    /// Avisos del sistema sobre la sesión: un error y una interrupción.
    private var signals: [Subscription]

    /// - Parameters:
    ///   - session: la sesión de captura de esta lectura
    ///   - center: por dónde llegan los avisos del sistema sobre la sesión
    ///   - device: la cámara; `nil` si el dispositivo no tiene ninguna
    init(
        pixelLimit: Int, coreQueue: DispatchQueue, session: AVCaptureSession = AVCaptureSession(),
        center: NotificationCenter = .default, device: Device? = DeviceCamera.back(),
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
    static func back() -> Device? {
        (AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
            ?? AVCaptureDevice.default(for: .video)).map { Device($0) }
    }

    /// La sesión de captura de esta lectura.
    var session: AVCaptureSession {
        feed.session
    }

    /// Vista con la imagen de esta cámara; `nil` si no hay cámara que enseñar.
    func makePreview() -> UIView? {
        device.map { $0.preview(feed.session) }
    }

    func start() {
        guard let device else {
            feed.fail()
            return
        }
        feed.start(device.open)
    }

    func stop() {
        signals = []
        feed.stop()
    }
}

extension DeviceCamera.Device {
    /// La cámara de verdad: su entrada, su enfoque y el giro de su imagen.
    init(_ camera: AVCaptureDevice) {
        self.init(
            open: {
                (try? AVCaptureDeviceInput(device: camera)).map { CaptureFeed.OpenCamera(input: $0, lens: camera) }
            },
            preview: { session in
                CameraPreviewView(session: session, angle: \.videoRotationAngleForHorizonLevelPreview) {
                    AVCaptureDevice.RotationCoordinator(device: camera, previewLayer: $0)
                }
            })
    }
}

/// El enfoque de una cámara, por lo que aquí se le pide. El de verdad es
/// `AVCaptureDevice`, que ya lo tiene todo.
protocol Lens: AnyObject {
    func lockForConfiguration() throws
    func unlockForConfiguration()
    func isFocusModeSupported(_ focusMode: AVCaptureDevice.FocusMode) -> Bool

    var focusMode: AVCaptureDevice.FocusMode { get set }
    var isAutoFocusRangeRestrictionSupported: Bool { get }
    var autoFocusRangeRestriction: AVCaptureDevice.AutoFocusRangeRestriction { get set }
}

extension AVCaptureDevice: Lens {}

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
    /// Una cámara abierta para una sesión: su entrada y, si la tiene, su enfoque.
    struct OpenCamera {
        let input: AVCaptureInput
        let lens: (any Lens)?
    }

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

    /// Enciende la sesión con la cámara que abre `open`, que se llama en la
    /// cola de la sesión; `nil` si la cámara no se puede abrir.
    func start(_ open: @escaping @Sendable () -> OpenCamera?) {
        Self.sessionQueue.async { [self] in
            if configure(open()) {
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
    private func configure(_ camera: OpenCamera?) -> Bool {
        session.beginConfiguration()
        defer {
            session.commitConfiguration()
        }
        guard let camera, session.canAddInput(camera.input) else {
            return false
        }
        session.addInput(camera.input)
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
        if let lens = camera.lens {
            focusNear(lens)
        }
        return true
    }

    /// Los códigos están en una pantalla cercana: el enfoque continuo empieza
    /// por ahí. Solo se pide lo que la cámara admite, y solo con su
    /// configuración tomada, que se devuelve siempre.
    private func focusNear(_ lens: any Lens) {
        guard (try? lens.lockForConfiguration()) != nil else {
            return
        }
        if lens.isFocusModeSupported(.continuousAutoFocus) {
            lens.focusMode = .continuousAutoFocus
        }
        if lens.isAutoFocusRangeRestrictionSupported {
            lens.autoFocusRangeRestriction = .near
        }
        lens.unlockForConfiguration()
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

    /// - Parameters:
    ///   - angle: dónde dice `rotation` cuánto hay que girar la imagen para
    ///     verla derecha; se observa, y la imagen se gira cada vez que cambia
    ///   - rotation: quien lo sabe para la capa de esta vista. El de verdad es
    ///     `AVCaptureDevice.RotationCoordinator`
    init<Rotation: NSObject>(
        session: AVCaptureSession, angle: KeyPath<Rotation, CGFloat>,
        rotation: (AVCaptureVideoPreviewLayer?) -> Rotation
    ) {
        super.init(frame: .zero)
        backgroundColor = .black
        let layer = previewLayer
        layer?.videoGravity = .resizeAspect
        layer?.session = session
        let rotation = rotation(layer)
        let turn = PreviewTurn(
            session: session, angle: { rotation[keyPath: angle] }, connection: { layer?.connection })
        self.turn = turn
        observation = rotation.observe(angle) { [weak turn] _, _ in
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

extension AVCaptureConnection: PreviewConnection {}

/// El permiso de cámara del sistema.
struct SystemCameraAccess: CameraAccess {
    /// Pregunta a la persona si da el permiso. La respuesta llega en cualquier hilo.
    typealias Ask = @Sendable (_ answer: @escaping @Sendable (Bool) -> Void) -> Void

    private let ask: Ask

    /// - Parameter ask: por omisión, la pregunta del sistema
    init(ask: @escaping Ask = { AVCaptureDevice.requestAccess(for: .video, completionHandler: $0) }) {
        self.ask = ask
    }

    func status() -> CameraPermission {
        CameraPermission(system: AVCaptureDevice.authorizationStatus(for: .video))
    }

    func request(_ answer: @escaping @MainActor (Bool) -> Void) {
        ask { granted in
            Task { @MainActor in
                answer(granted)
            }
        }
    }
}
