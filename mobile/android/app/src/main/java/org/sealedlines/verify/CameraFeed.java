package org.sealedlines.verify;

import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.params.OutputConfiguration;
import android.hardware.camera2.params.SessionConfiguration;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.util.Size;
import android.view.Surface;
import java.nio.ByteBuffer;
import java.util.List;

/**
 * Dispositivo de cámara de una lectura: vista previa y análisis en la misma
 * sesión. Cada imagen se entrega como luminancia y se descarta; nada se guarda.
 * Todo ocurre en el hilo del núcleo, que no termina: los avisos de la cámara
 * llegan siempre, también el de una apertura que ya nadie espera.
 */
final class CameraFeed {
    /** Lo que recibe quien lee. En el hilo del núcleo. */
    interface Listener {
        /** Imagen de luminancia. El búfer se reutiliza: no se conserva. */
        void onFrame(int width, int height, byte[] luma);

        /** La cámara no se pudo abrir o dejó de estar disponible. */
        void onFailure();
    }

    /** Imágenes en espera: la que se analiza y la siguiente. */
    private static final int PENDING_IMAGES = 2;

    private final CameraManager manager;
    private final String cameraId;
    private final Size size;
    private final Handler core;
    private final Listener listener;
    private final CameraLifecycle lifecycle = new CameraLifecycle();
    private final LumaFrame frame;
    private ImageReader reader;

    CameraFeed(
            CameraManager manager, String cameraId, Size size, Handler core, Listener listener) {
        this.manager = manager;
        this.cameraId = cameraId;
        this.size = size;
        this.core = core;
        this.listener = listener;
        this.frame = new LumaFrame(size.getWidth(), size.getHeight());
    }

    /** Pide la cámara. Sin efecto si la lectura ya empezó o ya terminó. */
    void start(Surface preview) {
        if (!lifecycle.begin()) {
            return;
        }
        reader =
                ImageReader.newInstance(
                        size.getWidth(),
                        size.getHeight(),
                        ImageFormat.YUV_420_888,
                        PENDING_IMAGES);
        reader.setOnImageAvailableListener(this::analyse, core);
        try {
            manager.openCamera(cameraId, core::post, new DeviceCallback(preview));
        } catch (CameraAccessException | SecurityException | IllegalArgumentException e) {
            fail();
        }
    }

    /** Suelta la cámara; si aún se está abriendo, se cierra en cuanto llegue. */
    void stop() {
        lifecycle.end();
        release();
    }

    /** La cámara no sirve: termina la lectura y lo dice, una sola vez. */
    private void fail() {
        boolean wasReading = lifecycle.fail();
        release();
        if (wasReading) {
            listener.onFailure();
        }
    }

    private void release() {
        if (reader != null) {
            reader.close();
            reader = null;
        }
    }

    /** Copia la luminancia de la última imagen y la entrega. */
    private void analyse(ImageReader source) {
        if (!lifecycle.open()) {
            return;
        }
        int width;
        int height;
        boolean fits;
        try (Image image = source.acquireLatestImage()) {
            if (image == null) {
                return;
            }
            width = image.getWidth();
            height = image.getHeight();
            fits = frame.take(new Luminance(image));
        } catch (IllegalStateException | IllegalArgumentException e) {
            // La cámara se cerró mientras llegaba la imagen: no hay nada que analizar.
            return;
        }
        if (!fits) {
            // La cámara entrega otro tamaño que el pedido: ninguna imagen servirá. Se dice,
            // en vez de dejar la lectura buscando códigos para siempre.
            fail();
            return;
        }
        listener.onFrame(width, height, frame.luma());
    }

    /** Plano de luminancia de una imagen de la cámara, fila a fila. */
    private static final class Luminance implements LumaFrame.Source {
        private final int width;
        private final int height;
        private final ByteBuffer buffer;
        private final int stride;

        Luminance(Image image) {
            Image.Plane plane = image.getPlanes()[0];
            this.width = image.getWidth();
            this.height = image.getHeight();
            this.buffer = plane.getBuffer();
            this.stride = plane.getRowStride();
        }

        @Override
        public int width() {
            return width;
        }

        @Override
        public int height() {
            return height;
        }

        @Override
        public void row(int row, byte[] into, int offset) {
            buffer.position(row * stride);
            buffer.get(into, offset, width);
        }
    }

    /** Apertura del dispositivo. */
    private final class DeviceCallback extends CameraDevice.StateCallback {
        private final Surface preview;

        DeviceCallback(Surface preview) {
            this.preview = preview;
        }

        @Override
        public void onOpened(CameraDevice camera) {
            if (!lifecycle.opened(camera::close)) {
                return;
            }
            try {
                Surface analysis = reader.getSurface();
                CaptureRequest.Builder request =
                        camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
                request.addTarget(preview);
                request.addTarget(analysis);
                request.set(
                        CaptureRequest.CONTROL_AF_MODE,
                        CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
                camera.createCaptureSession(
                        new SessionConfiguration(
                                SessionConfiguration.SESSION_REGULAR,
                                List.of(
                                        new OutputConfiguration(preview),
                                        new OutputConfiguration(analysis)),
                                core::post,
                                new SessionCallback(request.build())));
            } catch (CameraAccessException | IllegalStateException | IllegalArgumentException e) {
                fail();
            }
        }

        @Override
        public void onDisconnected(CameraDevice camera) {
            lost(camera);
        }

        @Override
        public void onError(CameraDevice camera, int error) {
            lost(camera);
        }

        /**
         * La cámara deja de servir. Si la lectura ya se quedó con ella, la
         * cierra al terminar; si el fallo llega antes que la apertura, nadie
         * la tiene y se cierra aquí.
         */
        private void lost(CameraDevice camera) {
            if (!lifecycle.open()) {
                camera.close();
            }
            fail();
        }
    }

    /** Sesión de captura: repite la misma petición hasta que se cierra. */
    private final class SessionCallback extends CameraCaptureSession.StateCallback {
        private final CaptureRequest request;

        SessionCallback(CaptureRequest request) {
            this.request = request;
        }

        @Override
        public void onConfigured(CameraCaptureSession session) {
            try {
                session.setRepeatingRequest(request, null, core);
            } catch (CameraAccessException | IllegalStateException e) {
                fail();
            }
        }

        @Override
        public void onConfigureFailed(CameraCaptureSession session) {
            fail();
        }
    }
}
