package org.sealedlines.verify;

import android.app.Activity;
import android.content.res.Configuration;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.os.Handler;
import android.util.Size;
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
 */
final class Scanner implements SurfaceHolder.Callback {
    /** Lo que la pantalla recibe de la lectura. */
    interface Listener {
        /** Imagen de luminancia. En el hilo del núcleo. */
        void onFrame(int width, int height, byte[] luma);

        /** No hay cámara o no se pudo usar. En el hilo principal. */
        void onUnavailable();
    }

    private final Activity activity;
    private final FrameLayout container;
    private final Handler core;
    private final Listener listener;
    private SurfaceView preview;
    private Size size;
    private CameraFeed feed;
    private boolean started;
    private boolean closed;

    Scanner(Activity activity, FrameLayout container, Handler core, Listener listener) {
        this.activity = activity;
        this.container = container;
        this.core = core;
        this.listener = listener;
    }

    /** Elige cámara y tamaño y muestra la vista previa; al estar lista, abre. */
    void open() {
        CameraManager manager = activity.getSystemService(CameraManager.class);
        String cameraId = null;
        try {
            cameraId = pickCamera(manager);
            size = cameraId == null ? null : pickSize(manager, cameraId);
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
        container.post(this::attachPreview);
    }

    /** Suelta la cámara y retira la vista previa. Se puede llamar dos veces. */
    void close() {
        if (closed) {
            return;
        }
        closed = true;
        if (preview != null) {
            preview.getHolder().removeCallback(this);
            container.removeView(preview);
        }
        if (feed != null) {
            core.post(feed::stop);
        }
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

    /** El mayor tamaño que el núcleo admite: más detalle para los códigos. */
    static Size pickSize(CameraManager manager, String id) throws CameraAccessException {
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
