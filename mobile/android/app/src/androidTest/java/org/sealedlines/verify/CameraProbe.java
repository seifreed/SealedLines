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
import android.os.HandlerThread;
import android.util.Size;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Lectura directa de la cámara del dispositivo con `camera2`, sin ninguna
 * clase de la aplicación. Dice si el dispositivo entrega imágenes: cuando no
 * las entrega ni aquí, una lectura de la aplicación que se queda sin imágenes
 * no es un fallo suyo, y cuando aquí sí llegan, lo es.
 */
final class CameraProbe {
    /** Las imágenes que espera cada comprobación de la pantalla de lectura, y una más. */
    private static final int WANTED = 3;

    private static final int PENDING_IMAGES = 2;
    private static final long CLOSE_SECONDS = 10;

    private final CountDownLatch arrived = new CountDownLatch(WANTED);
    private final CountDownLatch closed = new CountDownLatch(1);
    private final AtomicInteger images = new AtomicInteger();

    private CameraProbe() {}

    /**
     * `true` si la cámara entrega varias imágenes seguidas de ese tamaño antes
     * de que pase el plazo. Deja la cámara cerrada. Necesita el permiso.
     */
    static boolean delivers(CameraManager manager, String cameraId, Size size, long seconds)
            throws CameraAccessException, InterruptedException {
        return new CameraProbe().read(manager, cameraId, size, seconds);
    }

    private boolean read(CameraManager manager, String cameraId, Size size, long seconds)
            throws CameraAccessException, InterruptedException {
        HandlerThread thread = new HandlerThread("sonda de cámara");
        thread.start();
        Handler handler = new Handler(thread.getLooper());
        ImageReader reader =
                ImageReader.newInstance(
                        size.getWidth(), size.getHeight(), ImageFormat.YUV_420_888, PENDING_IMAGES);
        reader.setOnImageAvailableListener(this::count, handler);
        Opening device = new Opening(reader, handler);
        try {
            manager.openCamera(cameraId, handler::post, device);
            return arrived.await(seconds, TimeUnit.SECONDS);
        } catch (SecurityException e) {
            throw new IllegalStateException("La sonda necesita el permiso de cámara", e);
        } finally {
            handler.post(device::release);
            boolean released = closed.await(CLOSE_SECONDS, TimeUnit.SECONDS);
            reader.close();
            thread.quitSafely();
            if (!released) {
                throw new IllegalStateException("La sonda no llegó a cerrar la cámara");
            }
        }
    }

    private void count(ImageReader source) {
        try (Image image = source.acquireLatestImage()) {
            if (image != null && images.incrementAndGet() <= WANTED) {
                arrived.countDown();
            }
        }
    }

    /** Apertura, sesión con un único destino y cierre. Todo en el hilo de la sonda. */
    private final class Opening extends CameraDevice.StateCallback {
        private final ImageReader reader;
        private final Handler handler;
        private CameraDevice camera;
        private boolean released;

        Opening(ImageReader reader, Handler handler) {
            this.reader = reader;
            this.handler = handler;
        }

        /** Cierra la cámara, o deja dicho que se cierre si aún no ha llegado. */
        void release() {
            released = true;
            if (camera != null) {
                camera.close();
            } else {
                // Nada abierto: o no se abrió o se cerrará al llegar.
                closed.countDown();
            }
        }

        @Override
        public void onOpened(CameraDevice opened) {
            if (released) {
                opened.close();
                return;
            }
            camera = opened;
            try {
                CaptureRequest.Builder request =
                        opened.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
                request.addTarget(reader.getSurface());
                opened.createCaptureSession(
                        new SessionConfiguration(
                                SessionConfiguration.SESSION_REGULAR,
                                List.of(new OutputConfiguration(reader.getSurface())),
                                handler::post,
                                new Session(request.build())));
            } catch (CameraAccessException | IllegalStateException | IllegalArgumentException e) {
                // Sin sesión no llegan imágenes: el plazo lo dirá.
            }
        }

        @Override
        public void onClosed(CameraDevice gone) {
            closed.countDown();
        }

        @Override
        public void onDisconnected(CameraDevice lost) {
            lost.close();
        }

        @Override
        public void onError(CameraDevice lost, int error) {
            lost.close();
        }

        private final class Session extends CameraCaptureSession.StateCallback {
            private final CaptureRequest request;

            Session(CaptureRequest request) {
                this.request = request;
            }

            @Override
            public void onConfigured(CameraCaptureSession session) {
                try {
                    session.setRepeatingRequest(request, null, handler);
                } catch (CameraAccessException | IllegalStateException e) {
                    // Sin petición no llegan imágenes: el plazo lo dirá.
                }
            }

            @Override
            public void onConfigureFailed(CameraCaptureSession session) {}
        }
    }
}
