package org.sealedlines.verify;

import android.app.Activity;
import android.content.res.Configuration;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.params.OutputConfiguration;
import android.hardware.camera2.params.SessionConfiguration;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Size;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.widget.FrameLayout;
import java.nio.ByteBuffer;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Cámara trasera mientras dura una lectura de códigos. Cada imagen pasa al
 * núcleo como luminancia y se descarta; nada se guarda. La cámara se cierra
 * con {@link #close()}.
 */
final class Scanner implements SurfaceHolder.Callback {
    /** Lo que la pantalla recibe de la lectura. Siempre en el hilo principal. */
    interface Listener {
        /** Progreso o veredicto que devuelve el núcleo. */
        void onScan(JSONObject scan);

        /** No hay cámara o no se pudo abrir. */
        void onUnavailable();
    }

    private final Activity activity;
    private final FrameLayout container;
    private final Listener listener;
    private final HandlerThread thread = new HandlerThread("lector-de-codigos");
    private Handler handler;
    private SurfaceView preview;
    private Size size;
    private String cameraId;
    private ImageReader reader;
    private CameraDevice device;
    private byte[] luma;
    private boolean opening;
    private volatile boolean closed;
    private volatile boolean complete;

    Scanner(Activity activity, FrameLayout container, Listener listener) {
        this.activity = activity;
        this.container = container;
        this.listener = listener;
    }

    /** Elige cámara y tamaño y muestra la vista previa; al estar lista, abre. */
    void open() {
        thread.start();
        handler = new Handler(thread.getLooper());
        CameraManager manager = activity.getSystemService(CameraManager.class);
        try {
            cameraId = pickCamera(manager);
            size = cameraId == null ? null : pickSize(manager, cameraId);
        } catch (CameraAccessException | IllegalArgumentException e) {
            size = null;
        }
        if (size == null) {
            unavailable();
            return;
        }
        luma = new byte[size.getWidth() * size.getHeight()];
        preview = new SurfaceView(activity);
        preview.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        preview.getHolder().setFixedSize(size.getWidth(), size.getHeight());
        preview.getHolder().addCallback(this);
        container.post(this::attachPreview);
    }

    /** Cierra la cámara y retira la vista previa. Se puede llamar dos veces. */
    void close() {
        if (closed) {
            return;
        }
        closed = true;
        if (preview != null) {
            preview.getHolder().removeCallback(this);
            container.removeView(preview);
        }
        if (handler != null) {
            handler.post(this::release);
        }
        thread.quitSafely();
    }

    /** Vista previa centrada con la proporción de la imagen de la cámara. */
    private void attachPreview() {
        if (closed) {
            return;
        }
        boolean portrait =
                activity.getResources().getConfiguration().orientation
                        == Configuration.ORIENTATION_PORTRAIT;
        int imageWidth = portrait ? size.getHeight() : size.getWidth();
        int imageHeight = portrait ? size.getWidth() : size.getHeight();
        int width = container.getWidth();
        int height = container.getHeight();
        if (width <= 0 || height <= 0) {
            width = imageWidth;
            height = imageHeight;
        } else if ((long) width * imageHeight > (long) height * imageWidth) {
            width = (int) ((long) height * imageWidth / imageHeight);
        } else {
            height = (int) ((long) width * imageHeight / imageWidth);
        }
        container.addView(preview, new FrameLayout.LayoutParams(width, height, Gravity.CENTER));
    }

    private static String pickCamera(CameraManager manager) throws CameraAccessException {
        String fallback = null;
        for (String id : manager.getCameraIdList()) {
            Integer facing =
                    manager.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING);
            if (facing != null && facing == CameraCharacteristics.LENS_FACING_BACK) {
                return id;
            }
            if (fallback == null) {
                fallback = id;
            }
        }
        return fallback;
    }

    /** El mayor tamaño que el núcleo admite: más detalle para los códigos. */
    private static Size pickSize(CameraManager manager, String id) throws CameraAccessException {
        StreamConfigurationMap map =
                manager.getCameraCharacteristics(id)
                        .get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
        Size[] sizes = map == null ? null : map.getOutputSizes(ImageFormat.YUV_420_888);
        if (sizes == null) {
            return null;
        }
        long limit = Core.pixelLimit();
        Size best = null;
        for (Size candidate : sizes) {
            long pixels = (long) candidate.getWidth() * candidate.getHeight();
            boolean larger =
                    best == null || pixels > (long) best.getWidth() * best.getHeight();
            if (pixels <= limit && larger) {
                best = candidate;
            }
        }
        return best;
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {}

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        if (closed || opening) {
            return;
        }
        opening = true;
        reader =
                ImageReader.newInstance(
                        size.getWidth(), size.getHeight(), ImageFormat.YUV_420_888, 2);
        reader.setOnImageAvailableListener(this::analyse, handler);
        try {
            activity.getSystemService(CameraManager.class)
                    .openCamera(cameraId, handler::post, new DeviceCallback(holder.getSurface()));
        } catch (CameraAccessException | SecurityException | IllegalArgumentException e) {
            unavailable();
        }
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        if (!closed) {
            unavailable();
        }
    }

    /** En el hilo de la cámara: copia la luminancia y la entrega al núcleo. */
    private void analyse(ImageReader source) {
        if (closed || complete) {
            return;
        }
        int width;
        int height;
        try (Image image = source.acquireLatestImage()) {
            if (image == null) {
                return;
            }
            width = image.getWidth();
            height = image.getHeight();
            if (luma.length != width * height) {
                return;
            }
            Image.Plane plane = image.getPlanes()[0];
            ByteBuffer buffer = plane.getBuffer();
            int stride = plane.getRowStride();
            for (int row = 0; row < height; row++) {
                buffer.position(row * stride);
                buffer.get(luma, row * width, width);
            }
        } catch (IllegalStateException | IllegalArgumentException e) {
            // La cámara se cerró mientras llegaba la imagen: no hay nada que analizar.
            return;
        }
        JSONObject scan;
        try {
            scan = new JSONObject(Core.scanFrame(width, height, luma));
        } catch (JSONException e) {
            return;
        }
        if ("complete".equals(scan.optString("status"))) {
            // El veredicto ya está en el núcleo: no se analiza ninguna imagen más.
            complete = true;
        }
        activity.runOnUiThread(
                () -> {
                    if (!closed) {
                        listener.onScan(scan);
                    }
                });
    }

    private void unavailable() {
        activity.runOnUiThread(
                () -> {
                    if (!closed) {
                        listener.onUnavailable();
                    }
                });
    }

    /** En el hilo de la cámara: suelta el dispositivo y el lector de imágenes. */
    private void release() {
        if (device != null) {
            device.close();
            device = null;
        }
        if (reader != null) {
            reader.close();
            reader = null;
        }
    }

    /** Apertura del dispositivo: vista previa y análisis en la misma sesión. */
    private final class DeviceCallback extends CameraDevice.StateCallback {
        private final Surface previewSurface;

        DeviceCallback(Surface previewSurface) {
            this.previewSurface = previewSurface;
        }

        @Override
        public void onOpened(CameraDevice camera) {
            if (closed || reader == null) {
                camera.close();
                return;
            }
            device = camera;
            try {
                Surface analysis = reader.getSurface();
                CaptureRequest.Builder request =
                        camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
                request.addTarget(previewSurface);
                request.addTarget(analysis);
                request.set(
                        CaptureRequest.CONTROL_AF_MODE,
                        CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
                camera.createCaptureSession(
                        new SessionConfiguration(
                                SessionConfiguration.SESSION_REGULAR,
                                List.of(
                                        new OutputConfiguration(previewSurface),
                                        new OutputConfiguration(analysis)),
                                handler::post,
                                new SessionCallback(request.build())));
            } catch (CameraAccessException | IllegalStateException | IllegalArgumentException e) {
                unavailable();
            }
        }

        @Override
        public void onDisconnected(CameraDevice camera) {
            camera.close();
            unavailable();
        }

        @Override
        public void onError(CameraDevice camera, int error) {
            camera.close();
            unavailable();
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
                session.setRepeatingRequest(request, null, handler);
            } catch (CameraAccessException | IllegalStateException e) {
                unavailable();
            }
        }

        @Override
        public void onConfigureFailed(CameraCaptureSession session) {
            unavailable();
        }
    }
}
