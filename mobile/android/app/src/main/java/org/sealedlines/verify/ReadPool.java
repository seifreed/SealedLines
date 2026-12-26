package org.sealedlines.verify;

import java.util.concurrent.Executor;
import java.util.concurrent.SynchronousQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;

/**
 * Hilos que leen los documentos que entregan otras aplicaciones. Un proveedor
 * puede no contestar nunca y su lectura no se puede interrumpir desde aquí;
 * como la actividad está exportada, cualquiera puede pedir una lectura tras
 * otra. Por eso son pocos y no hay cola: con todos ocupados, la lectura
 * siguiente se rechaza ({@link java.util.concurrent.RejectedExecutionException})
 * en vez de sumar un hilo más o de esperar detrás de uno que no va a acabar.
 */
final class ReadPool {
    /** Lecturas a la vez: la de la persona y las que un proveedor deje colgadas. */
    private static final int READERS = 4;

    /** Lo que vive un hilo sin lecturas. */
    private static final long IDLE_SECONDS = 30;

    private ReadPool() {}

    static Executor create() {
        return new ThreadPoolExecutor(
                0, READERS, IDLE_SECONDS, TimeUnit.SECONDS, new SynchronousQueue<>());
    }
}
