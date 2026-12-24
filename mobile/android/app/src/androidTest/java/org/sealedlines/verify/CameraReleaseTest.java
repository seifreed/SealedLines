package org.sealedlines.verify;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assume.assumeNotNull;

import android.Manifest;
import android.app.Instrumentation;
import android.content.Context;
import android.graphics.SurfaceTexture;
import android.hardware.camera2.CameraManager;
import android.os.Handler;
import android.util.Size;
import android.view.Surface;
import androidx.test.platform.app.InstrumentationRegistry;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;

/**
 * La cámara real del dispositivo: toda lectura la devuelve al sistema, también
 * la que se cancela antes de que la cámara termine de abrirse (hallazgo 22 de
 * la auditoría). El sistema avisa de cuándo la cámara está libre u ocupada.
 */
public class CameraReleaseTest {
    private static final long QUIET_MILLIS = 2_000;

    private final Instrumentation instrumentation = InstrumentationRegistry.getInstrumentation();
    private final Context context = instrumentation.getTargetContext();
    private final CameraManager manager = context.getSystemService(CameraManager.class);
    private final Handler core = ((VerifyApplication) context.getApplicationContext()).core();
    private final AtomicInteger frames = new AtomicInteger();
    private final AtomicInteger failures = new AtomicInteger();
    /** Lo que el sistema dice de la cámara; `null` si el dispositivo no tiene. */
    private CameraWatch camera;

    private String cameraId;
    private Size size;
    private SurfaceTexture texture;
    private Surface surface;
    private CameraFeed feed;

    @Before
    public void openObserver() throws Exception {
        instrumentation
                .getUiAutomation()
                .grantRuntimePermission(context.getPackageName(), Manifest.permission.CAMERA);
        cameraId = Scanner.pickCamera(manager);
        assumeNotNull(cameraId);
        size =
                Scanner.pickSize(
                        manager.getCameraCharacteristics(cameraId), new NativeEngine().pixelLimit());
        assumeNotNull(size);
        texture = new SurfaceTexture(false);
        texture.setDefaultBufferSize(size.getWidth(), size.getHeight());
        surface = new Surface(texture);
        feed =
                new CameraFeed(
                        manager,
                        cameraId,
                        size,
                        core,
                        new CameraFeed.Listener() {
                            @Override
                            public void onFrame(int width, int height, byte[] luma) {
                                assertEquals(width * height, luma.length);
                                frames.incrementAndGet();
                            }

                            @Override
                            public void onFailure() {
                                failures.incrementAndGet();
                            }
                        });
        camera = new CameraWatch(manager, cameraId, core);
        camera.start();
    }

    @After
    public void closeObserver() throws InterruptedException {
        if (feed != null) {
            core.post(feed::stop);
        }
        try {
            if (camera != null) {
                // La lectura que quede abierta se suelta aquí: se espera a verlo.
                camera.stop();
            }
        } finally {
            if (surface != null) {
                surface.release();
                texture.release();
            }
        }
    }

    /** Siguiente aviso del sistema sobre la cámara, esperándolo. */
    private boolean next() throws InterruptedException {
        Boolean available = camera.next();
        assertTrue("El sistema no avisó del estado de la cámara", available != null);
        return available;
    }

    @Test
    public void readingCancelledWhileTheCameraOpensGivesItBack() throws Exception {
        // En el hilo del núcleo, la respuesta de la cámara no puede llegar
        // entre las dos llamadas: se cancela siempre antes de `onOpened`.
        core.post(
                () -> {
                    feed.start(surface);
                    feed.stop();
                });

        assertEquals("La cámara llegó a abrirse", false, next());
        assertEquals("La cámara abierta tarde debe cerrarse al llegar", true, next());
        assertNull("La cámara no debe volver a abrirse", camera.poll(QUIET_MILLIS));
        assertEquals(0, frames.get());
        assertEquals(0, failures.get());
    }

    @Test
    public void readingDeliversImagesAndGivesTheCameraBackWhenItEnds() throws Exception {
        core.post(() -> feed.start(surface));
        assertEquals(false, next());
        long deadline = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(Device.TIMEOUT_MILLIS);
        while (frames.get() == 0 && System.nanoTime() < deadline) {
            TimeUnit.MILLISECONDS.sleep(50);
        }
        assertTrue("La cámara no entregó ninguna imagen", frames.get() > 0);

        core.post(feed::stop);

        assertEquals(true, next());
        assertEquals(0, failures.get());
    }

    @Test
    public void readingThatEndedBeforeStartingNeverOpensTheCamera() throws Exception {
        core.post(
                () -> {
                    feed.stop();
                    feed.start(surface);
                });

        assertNull("La cámara no debe abrirse", camera.poll(QUIET_MILLIS));
        assertEquals(0, frames.get());
    }
}
