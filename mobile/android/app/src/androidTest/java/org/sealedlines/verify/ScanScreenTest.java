package org.sealedlines.verify;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assume.assumeNotNull;

import android.Manifest;
import android.content.Context;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraManager;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Size;
import android.view.KeyEvent;
import android.view.Surface;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;

/**
 * La pantalla de lectura con la cámara real del dispositivo, en las cuatro
 * orientaciones: la vista previa conserva la proporción de la imagen tal como
 * se ve, las imágenes llegan al verificador y la cámara se devuelve al salir.
 */
public class ScanScreenTest {
    private static final long TIMEOUT_SECONDS = 20;
    /** Diferencia admitida, en píxeles, por el redondeo al ajustar. */
    private static final int ROUNDING = 2;
    /** La imagen ocupa al menos esta parte del alto de la pantalla: 1 de 3. */
    private static final int VISIBLE_SHARE = 3;

    /** Resultado de {@link CameraProbe} en este dispositivo; `null` sin mirar aún. */
    private static Boolean cameraDelivers;

    private final Device device = new Device();
    private final Context context = device.instrumentation.getTargetContext();
    private final CameraManager manager = context.getSystemService(CameraManager.class);
    private final ScriptedEngine engine = new ScriptedEngine(null);
    private final HandlerThread observer = new HandlerThread("observador");
    /** `true`: la cámara queda libre; `false`: alguien la ha abierto. */
    private final BlockingQueue<Boolean> availability = new LinkedBlockingQueue<>();
    private final CameraManager.AvailabilityCallback callback =
            new CameraManager.AvailabilityCallback() {
                @Override
                public void onCameraAvailable(String id) {
                    if (id.equals(cameraId)) {
                        availability.add(true);
                    }
                }

                @Override
                public void onCameraUnavailable(String id) {
                    if (id.equals(cameraId)) {
                        availability.add(false);
                    }
                }
            };

    private String cameraId;
    private Size size;
    private int sensor;

    @Before
    public void findCamera() throws CameraAccessException, InterruptedException {
        device.instrumentation
                .getUiAutomation()
                .grantRuntimePermission(context.getPackageName(), Manifest.permission.CAMERA);
        cameraId = Scanner.pickCamera(manager);
        assumeNotNull(cameraId);
        CameraCharacteristics camera = manager.getCameraCharacteristics(cameraId);
        size = Scanner.pickSize(camera, engine.pixelLimit());
        assumeNotNull(size);
        Integer orientation = camera.get(CameraCharacteristics.SENSOR_ORIENTATION);
        assertNotNull(orientation);
        sensor = orientation;
        assertTrue(
                "La cámara de este dispositivo no entrega imágenes ni a una lectura directa con"
                        + " camera2, ajena a la aplicación: la lectura de códigos no se puede probar"
                        + " aquí (pasa con la escena virtual del emulador de Android 13; úsese"
                        + " -camera-back emulated)",
                deviceCameraDelivers());
        observer.start();
        manager.registerAvailabilityCallback(callback, new Handler(observer.getLooper()));
        assertEquals("La cámara debe estar libre antes de empezar", Boolean.TRUE, next());
        device.use(engine);
    }

    @After
    public void close() {
        device.close();
        manager.unregisterAvailabilityCallback(callback);
        observer.quitSafely();
    }

    /**
     * La cámara del dispositivo entrega imágenes a quien la abre, sea quien
     * sea. Se mira una vez por ejecución y sin código de la aplicación: así un
     * «no llegan imágenes» de las pruebas de abajo solo puede ser de ella.
     */
    private boolean deviceCameraDelivers() throws CameraAccessException, InterruptedException {
        synchronized (ScanScreenTest.class) {
            if (cameraDelivers == null) {
                cameraDelivers = CameraProbe.delivers(manager, cameraId, size, TIMEOUT_SECONDS);
            }
            return cameraDelivers;
        }
    }

    private Boolean next() throws InterruptedException {
        return availability.poll(TIMEOUT_SECONDS, TimeUnit.SECONDS);
    }

    private void startReading() throws InterruptedException {
        device.launch();
        device.click(R.id.scan_codes);
        device.awaitShown(R.id.scan);
        assertEquals("La lectura debe abrir la cámara", Boolean.FALSE, next());
    }

    /** La vista previa que hay en pantalla, o `null` si aún no está colocada. */
    private View preview() {
        ViewGroup container = device.activity().findViewById(R.id.preview);
        for (int i = 0; i < container.getChildCount(); i++) {
            View child = container.getChildAt(i);
            if (child instanceof SurfaceView && child.getWidth() > 0 && child.isShown()) {
                return child;
            }
        }
        return null;
    }

    /** Espera a que lleguen imágenes nuevas al verificador. */
    private void awaitFrames() {
        int seen = engine.frames.get();
        device.await("no llegan imágenes de la cámara", () -> engine.frames.get() > seen + 1);
    }

    /**
     * La vista previa ocupa el mayor hueco posible con la proporción de la
     * imagen ya girada: calculada aquí con la fórmula de la documentación de
     * `camera2` para una cámara trasera, no con el código de la aplicación.
     */
    private void assertPreviewKeepsTheImageUpright(int rotation) {
        device.await("la vista previa no llegó a colocarse", () -> preview() != null);
        int[] measured =
                device.onMain(
                        () -> {
                            View preview = preview();
                            View container = device.activity().findViewById(R.id.preview);
                            return new int[] {
                                preview.getWidth(),
                                preview.getHeight(),
                                container.getWidth(),
                                container.getHeight(),
                                preview.getLeft(),
                                preview.getTop(),
                                device.activity().findViewById(R.id.root).getHeight()
                            };
                        });
        boolean sideways = (sensor - rotation * 90 + 360) % 180 != 0;
        long imageWidth = sideways ? size.getHeight() : size.getWidth();
        long imageHeight = sideways ? size.getWidth() : size.getHeight();
        String where = "giro " + rotation * 90 + ", vista " + measured[0] + "×" + measured[1];

        assertTrue(where, measured[0] <= measured[2] && measured[1] <= measured[3]);
        assertTrue(
                where + ": no llena el hueco",
                measured[0] == measured[2] || measured[1] == measured[3]);
        assertTrue(
                where + ": deformada",
                Math.abs(measured[0] * imageHeight - measured[1] * imageWidth)
                        <= ROUNDING * Math.max(imageWidth, imageHeight));
        assertTrue(
                where + ": la imagen queda en una franja",
                measured[1] * VISIBLE_SHARE >= measured[6]);
        assertTrue(
                where + ": descentrada",
                Math.abs(2 * measured[4] + measured[0] - measured[2]) <= ROUNDING
                        && Math.abs(2 * measured[5] + measured[1] - measured[3]) <= ROUNDING);
    }

    /** Hallazgo 24 de la cuarta auditoría: orientación real del sensor y de la pantalla. */
    @Test
    public void previewFitsTheUprightImageInTheFourOrientationsAndTheReadingGoesOn()
            throws InterruptedException {
        startReading();
        assertPreviewKeepsTheImageUpright(Surface.ROTATION_0);
        awaitFrames();
        int resets = engine.resets.get();

        for (int rotation :
                new int[] {
                    Surface.ROTATION_90, Surface.ROTATION_270, Surface.ROTATION_180,
                    Surface.ROTATION_0
                }) {
            device.rotate(rotation);

            assertTrue("giro " + rotation * 90, device.visible(R.id.scan));
            assertPreviewKeepsTheImageUpright(rotation);
            awaitFrames();
        }

        assertEquals("La lectura debe ser la misma tras girar", resets, engine.resets.get());
        assertFalse(device.visible(R.id.home));
    }

    @Test
    public void halfTurnKeepsTheSameScreenAndTheSameCamera() throws InterruptedException {
        startReading();
        device.rotate(Surface.ROTATION_90);
        awaitFrames();
        availability.clear();
        int screens = device.created();

        device.rotate(Surface.ROTATION_270);

        assertEquals("Media vuelta no recrea la pantalla", screens, device.created());
        assertPreviewKeepsTheImageUpright(Surface.ROTATION_270);
        awaitFrames();
        assertTrue("La cámara no debe soltarse", availability.isEmpty());
    }

    @Test
    public void cancellingGivesTheCameraBackAndReturnsHome() throws InterruptedException {
        startReading();
        awaitFrames();

        device.click(R.id.scan_cancel);

        assertEquals("La cámara debe quedar libre", Boolean.TRUE, next());
        assertTrue(device.visible(R.id.home));
        assertFalse(device.visible(R.id.home_status));
        assertEquals(0, (int) device.onMain(this::previews));
    }

    private int previews() {
        return device.activity().<ViewGroup>findViewById(R.id.preview).getChildCount();
    }

    @Test
    public void backFromTheReadingGivesTheCameraBackAndReturnsHome() throws InterruptedException {
        startReading();

        device.instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK);

        assertEquals("La cámara debe quedar libre", Boolean.TRUE, next());
        device.awaitShown(R.id.home);
    }

    @Test
    public void progressIsWrittenOnceWhileTheSameFrameIsSeenAgain() throws InterruptedException {
        engine.frame = "{\"status\":\"partial\",\"received\":1,\"total\":8}";
        startReading();
        device.awaitText(R.id.scan_status, device.string(R.string.scan_progress, 1, 8));
        int[] written = new int[1];
        device.instrumentation.runOnMainSync(
                () ->
                        device.activity()
                                .<android.widget.TextView>findViewById(R.id.scan_status)
                                .addTextChangedListener(new Written(written)));

        awaitFrames();
        awaitFrames();

        assertEquals("El progreso no debe volver a escribirse", 0, written[0]);
    }

    @Test
    public void unreadableAnswerOfTheCoreEndsTheReadingWithARejectionAndFreesTheCamera()
            throws InterruptedException {
        engine.frame = "{\"status\":\"partial\",\"received\":\"1\",\"total\":8}";

        // La primera imagen ya termina la lectura: la pantalla de lectura puede
        // no llegar a verse desde aquí.
        device.launch();
        device.click(R.id.scan_codes);

        device.awaitText(R.id.verdict, device.string(R.string.rejected_title));
        assertEquals(
                device.string(R.string.error_code, "MOBILE_UNREADABLE"),
                device.text(R.id.verdict_code));
        assertEquals("La lectura debe abrir la cámara", Boolean.FALSE, next());
        assertEquals("La cámara debe quedar libre", Boolean.TRUE, next());
        assertEquals(1, engine.frames.get());
    }
}
