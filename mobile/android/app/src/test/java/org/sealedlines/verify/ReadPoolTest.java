package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/**
 * Menor 3 de la auditoría 14: un proveedor que no contesta nunca ocupa un hilo
 * de lectura, y quien repite «Abrir con» no consigue uno más por intento.
 */
class ReadPoolTest {
    private static final long TIMEOUT_SECONDS = 20;
    /** Lecturas que la aplicación admite a la vez. */
    private static final int READERS = 4;

    private final Executor pool = ReadPool.create();
    private final CountDownLatch release = new CountDownLatch(1);

    /** Ocupa `count` hilos con lecturas que no acaban hasta que se sueltan. */
    private CountDownLatch hang(int count) throws InterruptedException {
        CountDownLatch started = new CountDownLatch(count);
        CountDownLatch finished = new CountDownLatch(count);
        for (int i = 0; i < count; i++) {
            pool.execute(
                    () -> {
                        started.countDown();
                        try {
                            release.await();
                        } catch (InterruptedException e) {
                            Thread.currentThread().interrupt();
                        }
                        finished.countDown();
                    });
        }
        assertTrue(started.await(TIMEOUT_SECONDS, TimeUnit.SECONDS), "no hay un hilo por lectura");
        return finished;
    }

    @Test
    void readingsRunAtTheSameTimeUpToTheLimit() throws InterruptedException {
        CountDownLatch finished = hang(READERS);

        release.countDown();
        assertTrue(finished.await(TIMEOUT_SECONDS, TimeUnit.SECONDS));
    }

    @Test
    void readingBeyondTheLimitIsRefusedInsteadOfQueuedOrGivenAnotherThread()
            throws InterruptedException {
        CountDownLatch finished = hang(READERS);
        boolean[] ran = new boolean[1];

        assertThrows(RejectedExecutionException.class, () -> pool.execute(() -> ran[0] = true));

        release.countDown();
        assertTrue(finished.await(TIMEOUT_SECONDS, TimeUnit.SECONDS));
        assertFalse(ran[0]);
    }

    /**
     * Un hilo tarda un instante en volver a estar libre tras acabar su
     * lectura: se insiste hasta el plazo, y lo que se afirma es que el sitio
     * vuelve a haberlo.
     */
    @Test
    void readersThatFinishLeaveRoomForTheNextReadings() throws InterruptedException {
        CountDownLatch finished = hang(READERS);
        release.countDown();
        assertTrue(finished.await(TIMEOUT_SECONDS, TimeUnit.SECONDS));
        CountDownLatch done = new CountDownLatch(1);
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(TIMEOUT_SECONDS);

        boolean taken = false;
        while (!taken && System.nanoTime() < deadline) {
            try {
                pool.execute(done::countDown);
                taken = true;
            } catch (RejectedExecutionException e) {
                Thread.sleep(10);
            }
        }

        assertTrue(taken, "ningún hilo quedó libre");
        assertTrue(done.await(TIMEOUT_SECONDS, TimeUnit.SECONDS));
    }
}
