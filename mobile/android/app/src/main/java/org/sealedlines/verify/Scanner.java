package org.sealedlines.verify;

import android.app.Activity;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.os.Handler;
import android.util.Size;
import android.view.Display;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.widget.FrameLayout;

/**
 * Lectura de códigos en pantalla: elige la cámara trasera, muestra su vista
 * previa y pone en marcha un {@link CameraFeed}. Vive lo que la pantalla de
 * lectura; {@link #close()} suelta la cámara. Se usa en el hilo principal.
 *
 * <p>El sistema gira por su cuenta la imagen que llega a la vista previa; aquí
 * solo se le da el tamaño que conserva su proporción, que depende de cómo esté
 * montado el sensor y de cómo esté girada la pantalla.
 */
final class Scanner implements SurfaceHolder.Callback, View.OnLayoutChangeListener {
    /** Lo que la pantalla recibe de la lectura. */
    interface Listener {
        /** Imagen de luminancia. En el hilo del núcleo. */
        void onFrame(int width, int height, byte[] luma);

        /** No hay cámara o no se pudo usar. En el hilo principal. */
        void onUnavailable();
    }

    private static final int QUARTER_TURN = 90;

    private final Activity activity;
    private final FrameLayout container;
    private final Handler core;
    private final long pixelLimit;
    private final Listener listener;
    private SurfaceView preview;
    private Size size;
    private int sensorOrientation;
    private boolean front;
    private CameraFeed feed;
    private boolean started;
    private boolean closed;

    /** @param pixelLimit píxeles que el núcleo admite en una imagen */
    Scanner(
            Activity activity,
            FrameLayout container,
            Handler core,
            long pixelLimit,
            Listener listener) {
        this.activity = activity;
        this.container = container;
        this.core = core;
        this.pixelLimit = pixelLimit;
        this.listener = listener;
    }

    /** Elige cámara y tamaño y muestra la vista previa; al estar lista, abre. */
    void open() {
        CameraManager manager = activity.getSystemService(CameraManager.class);
        String cameraId = null;
        try {
            cameraId = pickCamera(manager);
            if (cameraId != null) {
                describe(manager.getCameraCharacteristics(cameraId));
            }
        } catch (CameraAccessException | IllegalArgumentException e) {
            size = null;
        }
        if (size == null) {
            container.post(this::unavailable);
            return;
        }
        feed = new CameraFeed(manager, cameraId, size, core, new FeedListener());
        preview = new SurfaceView(activity);
        preview.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        preview.getHolder().setFixedSize(size.getWidth(), size.getHeight());
        preview.getHolder().addCallback(this);
        container.addOnLayoutChangeListener(this);
        container.post(this::place);
    }

    /** Suelta la cámara y retira la vista previa. Se puede llamar dos veces. */
    void close() {
        if (closed) {
            return;
        }
        closed = true;
        container.removeOnLayoutChangeListener(this);
        if (preview != null) {
            preview.getHolder().removeCallback(this);
            container.removeView(preview);
        }
        if (feed != null) {
            core.post(feed::stop);
        }
    }

    /** Tamaño de imagen y montaje del sensor de la cámara elegida. */
    private void describe(CameraCharacteristics camera) {
        size = pickSize(camera, pixelLimit);
        Integer orientation = camera.get(CameraCharacteristics.SENSOR_ORIENTATION);
        Integer facing = camera.get(CameraCharacteristics.LENS_FACING);
        sensorOrientation = orientation == null ? 0 : orientation;
        front = facing != null && facing == CameraCharacteristics.LENS_FACING_FRONT;
    }

    /**
     * Vista previa centrada en su hueco con la proporción de la imagen tal
     * como se ve. Mientras el hueco no tenga medida no se coloca: se hará al
     * medirse.
     */
    private void place() {
        if (closed) {
            return;
        }
        Display display = container.getDisplay();
        int turned = display == null ? 0 : display.getRotation() * QUARTER_TURN;
        int[] fitted =
                PreviewGeometry.fit(
                        container.getWidth(),
                        container.getHeight(),
                        size.getWidth(),
                        size.getHeight(),
                        PreviewGeometry.rotation(sensorOrientation, turned, front));
        if (fitted[0] == 0 || fitted[1] == 0) {
            return;
        }
        if (preview.getParent() == null) {
            container.addView(
                    preview, new FrameLayout.LayoutParams(fitted[0], fitted[1], Gravity.CENTER));
        } else if (preview.getLayoutParams().width != fitted[0]
                || preview.getLayoutParams().height != fitted[1]) {
            preview.setLayoutParams(
                    new FrameLayout.LayoutParams(fitted[0], fitted[1], Gravity.CENTER));
        }
    }

    /** El hueco cambia de medida: la vista previa se vuelve a ajustar. */
    @Override
    public void onLayoutChange(
            View view,
            int left,
            int top,
            int right,
            int bottom,
            int oldLeft,
            int oldTop,
            int oldRight,
            int oldBottom) {
        if (right - left != oldRight - oldLeft || bottom - top != oldBottom - oldTop) {
            // Fuera de la pasada de medida en curso.
            container.post(this::place);
        }
    }

    /** La cámara trasera o, si no hay, la primera. `null` si no hay ninguna. */
    static String pickCamera(CameraManager manager) throws CameraAccessException {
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

    /**
     * El mayor tamaño que el núcleo admite: más detalle para los códigos.
     * `null` si la cámara no ofrece ninguno.
     */
    static Size pickSize(CameraCharacteristics camera, long pixelLimit) {
        StreamConfigurationMap map =
                camera.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
        Size[] sizes = map == null ? null : map.getOutputSizes(ImageFormat.YUV_420_888);
        if (sizes == null) {
            return null;
        }
        Size best = null;
        for (Size candidate : sizes) {
            long pixels = (long) candidate.getWidth() * candidate.getHeight();
            boolean larger =
                    best == null || pixels > (long) best.getWidth() * best.getHeight();
            if (pixels <= pixelLimit && larger) {
                best = candidate;
            }
        }
        return best;
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {}

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        if (closed || started) {
            return;
        }
        started = true;
        Surface surface = holder.getSurface();
        core.post(() -> feed.start(surface));
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        unavailable();
    }

    private void unavailable() {
        if (!closed) {
            listener.onUnavailable();
        }
    }

    /** Del hilo del núcleo a la pantalla. */
    private final class FeedListener implements CameraFeed.Listener {
        @Override
        public void onFrame(int width, int height, byte[] luma) {
            listener.onFrame(width, height, luma);
        }

        @Override
        public void onFailure() {
            activity.runOnUiThread(Scanner.this::unavailable);
        }
    }
}
