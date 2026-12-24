@preconcurrency import AVFoundation
import UIKit
import os

/// La cámara trasera del dispositivo, tal como la usa la pantalla de lectura.
/// Recibe los avisos del sistema sobre la sesión de captura y deja el trabajo
/// con ella a `CaptureFeed`.
@MainActor
final class DeviceCamera: Camera {
    private let feed: CaptureFeed
    private let device: AVCaptureDevice?
    /// Avisos del sistema sobre la sesión.
    private var observers: [NSObjectProtocol] = []

    init(pixelLimit: Int, coreQueue: DispatchQueue, listener: CameraListener) {
        feed = CaptureFeed(pixelLimit: pixelLimit, coreQueue: coreQueue, listener: listener)
        // La cámara trasera o, si no hay, la que haya.
        device =
            AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
            ?? AVCaptureDevice.default(for: .video)
    }

    func makePreview() -> UIView? {
        device.map { CameraPreviewView(session: feed.session, device: $0) }
    }

    func start() {
        guard let device else {
            feed.fail()
            return
        }
        let center = NotificationCenter.default
        let session = feed.session
        observers = [
            center.addObserver(forName: AVCaptureSession.runtimeErrorNotification, object: session, queue: nil) {
                [feed] _ in feed.fail()
            },
            center.addObserver(forName: AVCaptureSession.wasInterruptedNotification, object: session, queue: nil) {
                [feed] notice in
                // Pasar a segundo plano ya termina la lectura por su cuenta, sin aviso.
                let reason = (notice.userInfo?[AVCaptureSessionInterruptionReasonKey] as? Int)
                    .flatMap(AVCaptureSession.InterruptionReason.init(rawValue:))
                if reason != .videoDeviceNotAvailableInBackground {
                    feed.fail()
                }
            },
        ]
        feed.start(device)
    }

    func stop() {
        observers.forEach(NotificationCenter.default.removeObserver)
        observers = []
        feed.stop()
    }
}

/// Sesión de captura de una lectura: vista previa y análisis en la misma
/// sesión. Cada imagen se entrega como luminancia (plano Y) y se descarta; nada
/// se guarda. Los códigos no los busca la plataforma: los busca el núcleo en esa
/// luminancia.
///
/// La sesión se configura, se enciende y se apaga en una cola propia y en
/// orden, de modo que una lectura que se cancela mientras la cámara todavía se
/// está encendiendo la apaga igualmente en cuanto termina de encenderse. Las
/// imágenes salen por la cola del núcleo, la misma que serializa sus llamadas.
final class CaptureFeed: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate, @unchecked Sendable {
    let session = AVCaptureSession()
    private let sessionQueue = DispatchQueue(label: "org.sealedlines.verify.camara")
    private let coreQueue: DispatchQueue
    private let pixelLimit: Int
    private let listener: CameraListener
    /// El fallo ya se ha contado: se cuenta una sola vez.
    private let failed = OSAllocatedUnfairLock(initialState: false)

    init(pixelLimit: Int, coreQueue: DispatchQueue, listener: CameraListener) {
        self.pixelLimit = pixelLimit
        self.coreQueue = coreQueue
        self.listener = listener
    }

    func start(_ device: AVCaptureDevice) {
        sessionQueue.async { [self] in
            if configure(device) {
                session.startRunning()
            } else {
                fail()
            }
        }
    }

    func stop() {
        sessionQueue.async { [self] in
            if session.isRunning {
                session.stopRunning()
            }
            session.beginConfiguration()
            session.outputs.forEach(session.removeOutput)
            session.inputs.forEach(session.removeInput)
            session.commitConfiguration()
        }
    }

    /// Entrada, tamaño y salida de la sesión. `false` si la cámara no sirve.
    private func configure(_ device: AVCaptureDevice) -> Bool {
        session.beginConfiguration()
        defer {
            session.commitConfiguration()
        }
        guard let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input) else {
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
        // Solo interesa la última imagen: la que llega mientras se analiza otra se descarta.
        output.alwaysDiscardsLateVideoFrames = true
        output.setSampleBufferDelegate(self, queue: coreQueue)
        guard session.canAddOutput(output) else {
            return false
        }
        session.addOutput(output)
        if session.isMultitaskingCameraAccessSupported {
            // En un iPad con dos aplicaciones a la vista la lectura sigue.
            session.isMultitaskingCameraAccessEnabled = true
        }
        focusNear(device)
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

    /// Copia la luminancia de la imagen y la entrega. En la cola del núcleo.
    func captureOutput(
        _ output: AVCaptureOutput, didOutput sampleBuffer: CMSampleBuffer, from connection: AVCaptureConnection
    ) {
        guard let image = CMSampleBufferGetImageBuffer(sampleBuffer),
            CVPixelBufferLockBaseAddress(image, .readOnly) == kCVReturnSuccess
        else {
            return
        }
        defer {
            CVPixelBufferUnlockBaseAddress(image, .readOnly)
        }
        let width = CVPixelBufferGetWidthOfPlane(image, 0)
        let height = CVPixelBufferGetHeightOfPlane(image, 0)
        let stride = CVPixelBufferGetBytesPerRowOfPlane(image, 0)
        guard let plane = CVPixelBufferGetBaseAddressOfPlane(image, 0),
            CaptureSize.fits(width: width, height: height, pixelLimit: pixelLimit), stride >= width
        else {
            // La cámara entrega un tamaño que el núcleo no admite: ninguna imagen
            // servirá. Se dice, en vez de dejar la lectura buscando para siempre.
            fail()
            return
        }
        var luma = Data(count: width * height)
        luma.withUnsafeMutableBytes { target in
            guard let start = target.baseAddress else {
                return
            }
            for row in 0..<height {
                memcpy(start + row * width, plane + row * stride, width)
            }
        }
        listener.frame(width, height, luma)
    }
}

/// Imagen de la cámara en pantalla. La capa conserva la proporción de la imagen
/// y la gira para que se vea derecha con el dispositivo en cualquier posición.
final class CameraPreviewView: UIView {
    private var rotation: AVCaptureDevice.RotationCoordinator?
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
        previewLayer?.videoGravity = .resizeAspect
        previewLayer?.session = session
        let rotation = AVCaptureDevice.RotationCoordinator(device: device, previewLayer: previewLayer)
        self.rotation = rotation
        observation = rotation.observe(\.videoRotationAngleForHorizonLevelPreview) { [weak self] _, _ in
            Task { @MainActor in
                self?.turn()
            }
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        // La conexión no existe hasta que la sesión tiene su entrada.
        turn()
    }

    private func turn() {
        if let angle = rotation?.videoRotationAngleForHorizonLevelPreview,
            let connection = previewLayer?.connection, connection.isVideoRotationAngleSupported(angle) {
            connection.videoRotationAngle = angle
        }
    }
}

/// El permiso de cámara del sistema.
struct SystemCameraAccess: CameraAccess {
    func status() -> CameraPermission {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized: .granted
        case .notDetermined: .undetermined
        default: .denied
        }
    }

    func request(_ answer: @escaping @MainActor (Bool) -> Void) {
        AVCaptureDevice.requestAccess(for: .video) { granted in
            Task { @MainActor in
                answer(granted)
            }
        }
    }
}
