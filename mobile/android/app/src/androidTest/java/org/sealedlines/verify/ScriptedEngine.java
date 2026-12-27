package org.sealedlines.verify;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Verificador de pega para las pruebas en dispositivo: responde lo que la
 * prueba le dice, también lo que el núcleo real nunca respondería. Las
 * respuestas se escriben como las escribe el núcleo y se leen como las lee
 * {@link NativeEngine}.
 */
final class ScriptedEngine implements Presenter.Engine {
    private static final long HELD_SECONDS = 30;

    private final Presenter.Engine real = new NativeEngine();
    final AtomicInteger frames = new AtomicInteger();
    final AtomicInteger resets = new AtomicInteger();
    /** Respuesta a cualquier archivo; `null` lanza una `RuntimeException`, como el puente. */
    volatile String file;
    volatile String frame = "{\"status\":\"idle\"}";
    volatile String comparison = "{\"status\":\"matched\"}";
    /** Si no es `null`, la comprobación de un archivo espera a que se abra. */
    volatile CountDownLatch held;

    ScriptedEngine(String file) {
        this.file = file;
    }

    @Override
    public int fileLimit() {
        return real.fileLimit();
    }

    @Override
    public int pixelLimit() {
        return real.pixelLimit();
    }

    @Override
    public Report openFile(byte[] bytes) {
        CountDownLatch gate = held;
        if (gate != null) {
            await(gate);
        }
        if (file == null) {
            // La misma clase que lanza el puente JNI, no una más estrecha.
            throw new RuntimeException("el núcleo falla");
        }
        return Report.parse(file);
    }

    private static void await(CountDownLatch gate) {
        try {
            if (!gate.await(HELD_SECONDS, TimeUnit.SECONDS)) {
                throw new IllegalStateException("nadie soltó la comprobación");
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException(e);
        }
    }

    @Override
    public ScanEvent scanFrame(int width, int height, byte[] luma) {
        frames.incrementAndGet();
        return ScanEvent.parse(frame);
    }

    @Override
    public Comparison compare(String reference) {
        return Comparison.parse(comparison);
    }

    @Override
    public void reset() {
        resets.incrementAndGet();
    }
}
