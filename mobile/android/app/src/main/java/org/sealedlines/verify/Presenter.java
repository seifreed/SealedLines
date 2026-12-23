package org.sealedlines.verify;

import java.io.IOException;
import java.util.concurrent.Executor;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Estado de la aplicación y sus transiciones, sin ninguna clase de Android.
 * Sobrevive a los giros de pantalla: la actividad se engancha y se suelta, y
 * un resultado que llega entre medias se pinta al volver a engancharse.
 *
 * <p>Cada petición (abrir un archivo, leer con la cámara, volver al inicio)
 * recibe un identificador nuevo y vacía la sesión del núcleo. Un resultado solo
 * se acepta con el identificador vigente, así que uno atrasado ni cambia la
 * pantalla ni deja nada en el núcleo: todas las llamadas al núcleo pasan por
 * un único hilo y el vaciado de la petición nueva va siempre detrás.
 *
 * <p>Salvo {@link #frame}, que se llama en el hilo del núcleo, todo se llama
 * en el hilo principal.
 */
final class Presenter {
    /** El verificador. Cada respuesta es una proyección JSON. */
    interface Engine {
        String openFile(byte[] bytes);

        String scanFrame(int width, int height, byte[] luma);

        String compare(String reference);

        void reset();
    }

    /** Origen de los bytes de un archivo elegido por la persona. */
    interface Source {
        byte[] read() throws IOException;
    }

    /** Quien pinta el estado. */
    interface View {
        void render(ViewState state);
    }

    private final Engine engine;
    private final Executor io;
    private final Executor core;
    private final Executor main;
    private final AtomicLong generation = new AtomicLong();
    /** Lectura que ya dio su veredicto. Solo en el hilo del núcleo. */
    private long finishedScan = -1;

    private ViewState state = ViewState.home(0, ViewState.Notice.NONE);
    private View view;

    /**
     * @param io lecturas de archivos, que pueden tardar
     * @param core único hilo que llama al núcleo, en orden
     * @param main hilo principal
     */
    Presenter(Engine engine, Executor io, Executor core, Executor main) {
        this.engine = engine;
        this.io = io;
        this.core = core;
        this.main = main;
    }

    ViewState state() {
        return state;
    }

    /** Engancha la pantalla y le pinta el estado actual. */
    void attach(View attached) {
        view = attached;
        attached.render(state);
    }

    void detach() {
        view = null;
    }

    /** Inicio: olvida el veredicto y la lectura. */
    void home() {
        begin(ViewState.Notice.NONE);
    }

    /** Lee y comprueba un archivo; mientras, el inicio avisa de que trabaja. */
    void open(Source source) {
        long ticket = begin(ViewState.Notice.WORKING);
        io.execute(
                () -> {
                    byte[] bytes;
                    try {
                        bytes = source.read();
                    } catch (IOException e) {
                        bytes = null;
                    }
                    byte[] read = bytes;
                    core.execute(() -> verify(ticket, read));
                });
    }

    /** Empieza una lectura con la cámara. */
    void scan() {
        show(ViewState.scan(next()));
    }

    void cameraDenied() {
        begin(ViewState.Notice.CAMERA_DENIED);
    }

    /** La cámara de la lectura `ticket` no se puede usar. */
    void cameraUnavailable(long ticket) {
        if (current(ticket) && state.screen == ViewState.Screen.SCAN) {
            begin(ViewState.Notice.CAMERA_UNAVAILABLE);
        }
    }

    /** Imagen de la cámara de la lectura `ticket`. En el hilo del núcleo. */
    void frame(long ticket, int width, int height, byte[] luma) {
        if (!current(ticket) || ticket == finishedScan) {
            return;
        }
        ScanEvent event = ScanEvent.parse(engine.scanFrame(width, height, luma));
        if (event.status == ScanEvent.Status.COMPLETE) {
            // El veredicto ya está en el núcleo: no se analiza ninguna imagen más.
            finishedScan = ticket;
        }
        if (event.status != ScanEvent.Status.IDLE) {
            main.execute(() -> scanned(ticket, event));
        }
    }

    /** Coteja la referencia dictada con la del recibo a la vista. */
    void compare(String reference) {
        boolean verified =
                state.screen == ViewState.Screen.RESULT
                        && state.report.status == Report.Status.VERIFIED;
        if (!verified || reference.trim().isEmpty()) {
            return;
        }
        long ticket = state.ticket;
        core.execute(
                () -> {
                    if (!current(ticket)) {
                        return;
                    }
                    Comparison result = Comparison.parse(engine.compare(reference));
                    main.execute(() -> compared(ticket, result));
                });
    }

    /** «Atrás»: vuelve al inicio. `false` si ya se está en él. */
    boolean back() {
        if (state.screen == ViewState.Screen.HOME) {
            return false;
        }
        home();
        return true;
    }

    /** La aplicación deja de estar delante: la lectura con la cámara termina. */
    void leave() {
        if (state.screen == ViewState.Screen.SCAN) {
            home();
        }
    }

    private boolean current(long ticket) {
        return ticket == generation.get();
    }

    /** Petición nueva: invalida las anteriores y vacía el núcleo tras ellas. */
    private long next() {
        long ticket = generation.incrementAndGet();
        core.execute(engine::reset);
        return ticket;
    }

    private long begin(ViewState.Notice notice) {
        long ticket = next();
        show(ViewState.home(ticket, notice));
        return ticket;
    }

    private void show(ViewState next) {
        state = next;
        if (view != null) {
            view.render(next);
        }
    }

    /** En el hilo del núcleo: comprueba los bytes si la petición sigue vigente. */
    private void verify(long ticket, byte[] bytes) {
        if (!current(ticket)) {
            return;
        }
        Report report = bytes == null ? null : Report.parse(engine.openFile(bytes));
        main.execute(() -> verified(ticket, report));
    }

    private void verified(long ticket, Report report) {
        if (!current(ticket)) {
            return;
        }
        show(
                report == null
                        ? ViewState.home(ticket, ViewState.Notice.FILE_UNREADABLE)
                        : state.result(report));
    }

    private void scanned(long ticket, ScanEvent event) {
        if (!current(ticket) || state.screen != ViewState.Screen.SCAN) {
            return;
        }
        show(
                event.status == ScanEvent.Status.COMPLETE
                        ? state.result(event.report)
                        : state.scanning(event));
    }

    private void compared(long ticket, Comparison result) {
        if (current(ticket) && state.screen == ViewState.Screen.RESULT) {
            show(state.compared(result));
        }
    }
}
