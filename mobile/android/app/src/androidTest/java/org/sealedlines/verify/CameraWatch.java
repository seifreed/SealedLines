package org.sealedlines.verify;

import static org.junit.Assert.assertTrue;

import android.hardware.camera2.CameraManager;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.SystemClock;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * Lo que el sistema dice de una cámara: libre u ocupada. El sistema avisa de
 * cada cambio, y lo hace después de que la aplicación la abra o la suelte: una
 * cámara recién soltada sigue constando como ocupada un momento, más largo en
 * un emulador lento. Por eso nada se lee aquí una sola vez: toda comprobación
 * espera al aviso, con el plazo del arnés.
 */
final class CameraWatch {
    /** Lo que la cámara debe seguir libre para darla por asentada. */
    private static final long STABLE_MILLIS = 500;

    private final CameraManager manager;
    private final String cameraId;
    /** Hilo del núcleo, donde la aplicación abre y suelta la cámara. */
    private final Handler core;
    private final HandlerThread observer = new HandlerThread("observador de la cámara");
    /** Avisos sin leer, en orden. `true`: queda libre; `false`: alguien la ha abierto. */
    private final BlockingQueue<Boolean> notices = new LinkedBlockingQueue<>();
    /** El último aviso recibido, leído o no; `null` si el sistema aún no ha dicho nada. */
    private volatile Boolean free;
    private boolean started;

    private final CameraManager.AvailabilityCallback callback =
            new CameraManager.AvailabilityCallback() {
                @Override
                public void onCameraAvailable(String id) {
                    record(id, true);
                }

                @Override
                public void onCameraUnavailable(String id) {
                    record(id, false);
                }
            };

    CameraWatch(CameraManager manager, String cameraId, Handler core) {
        this.manager = manager;
        this.cameraId = cameraId;
        this.core = core;
    }

    private void record(String id, boolean available) {
        if (id.equals(cameraId)) {
            free = available;
            notices.add(available);
        }
    }

    /**
     * Empieza a escuchar y espera a que la cámara esté libre: la que usó la
     * prueba anterior puede no haber terminado de soltarse.
     */
    void start() throws InterruptedException {
        observer.start();
        manager.registerAvailabilityCallback(callback, new Handler(observer.getLooper()));
        started = true;
        awaitFree("La cámara debe estar libre antes de empezar");
    }

    /**
     * Espera a que la cámara quede como la encontró, libre, y deja de
     * escuchar. Sin efecto si no llegó a empezar.
     */
    void stop() throws InterruptedException {
        if (!started) {
            return;
        }
        try {
            awaitFree("La cámara debe quedar libre al terminar");
        } finally {
            manager.unregisterAvailabilityCallback(callback);
            observer.quitSafely();
        }
    }

    /**
     * Espera a que el sistema dé la cámara por libre y a que siga así un
     * momento: una apertura que la aplicación ya tenía pedida puede llegar
     * después, y se cierra al llegar. Al volver no queda ningún aviso sin leer.
     */
    void awaitFree(String otherwise) throws InterruptedException {
        long deadline = SystemClock.uptimeMillis() + Device.TIMEOUT_MILLIS;
        settleCore(deadline);
        Boolean last = free;
        while (true) {
            long left = deadline - SystemClock.uptimeMillis();
            boolean isFree = Boolean.TRUE.equals(last);
            Boolean notice =
                    notices.poll(
                            Math.max(0, isFree ? Math.min(STABLE_MILLIS, left) : left),
                            TimeUnit.MILLISECONDS);
            if (notice != null) {
                last = notice;
                assertTrue(otherwise + ": no deja de cambiar", left > 0);
            } else {
                assertTrue(
                        otherwise + (last == null ? ": el sistema no avisó de su estado" : ""),
                        isFree);
                return;
            }
        }
    }

    /** Lo que la aplicación ya había encargado al hilo del núcleo, hecho. */
    private void settleCore(long deadline) throws InterruptedException {
        CountDownLatch done = new CountDownLatch(1);
        core.post(done::countDown);
        assertTrue(
                "El hilo del núcleo no atendió lo pendiente",
                done.await(
                        Math.max(0, deadline - SystemClock.uptimeMillis()),
                        TimeUnit.MILLISECONDS));
    }

    /** Siguiente aviso del sistema, esperándolo: `null` si no llega en el plazo del arnés. */
    Boolean next() throws InterruptedException {
        return poll(Device.TIMEOUT_MILLIS);
    }

    /** Siguiente aviso del sistema, o `null` si no llega en ese tiempo. */
    Boolean poll(long millis) throws InterruptedException {
        return notices.poll(millis, TimeUnit.MILLISECONDS);
    }

    /** Da por leídos los avisos recibidos hasta ahora. */
    void forget() {
        notices.clear();
    }

    /** No ha llegado ningún aviso desde el último leído u olvidado. */
    boolean silent() {
        return notices.isEmpty();
    }
}
