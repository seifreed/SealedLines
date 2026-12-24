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
 * pantalla ni deja nada en el núcleo: todas las llamadas a la sesión del
 * núcleo pasan por un único hilo y el vaciado de la petición nueva va siempre
 * detrás.
 *
 * <p>La sesión del núcleo es una por proceso, y los identificadores salen de un
 * contador que es de ella: si una pantalla que se cierra y la que la sustituye
 * tienen cada una su estado, la petición de una deja sin vigencia las de la
 * otra, y la que se cierra no vacía un núcleo que ya atiende a su sucesora.
 *
 * <p>Una llamada al núcleo que falla o una respuesta que no se entiende es un
 * rechazo con su código, nunca una entrega comprobada ni un cierre del proceso.
 *
 * <p>Salvo {@link #frame}, que se llama en el hilo del núcleo, todo se llama
 * en el hilo principal.
 */
final class Presenter {
    /**
     * El verificador. Cada respuesta es una proyección JSON. Los dos límites
     * son constantes del núcleo: no tocan su sesión y se pueden pedir en
     * cualquier hilo.
     */
    interface Engine {
        /** Bytes que se leen de un archivo como máximo. */
        int fileLimit();

        /** Píxeles que el lector admite en una imagen de cámara. */
        int pixelLimit();

        String openFile(byte[] bytes);

        String scanFrame(int width, int height, byte[] luma);

        String compare(String reference);

        void reset();
    }

    /** Origen de los bytes de un archivo elegido por la persona. */
    interface Source {
        /** Los primeros `limit` bytes, o todos si son menos. */
        byte[] read(int limit) throws IOException;
    }

    /** Quien pinta el estado. */
    interface View {
        void render(ViewState state);
    }

    private final Engine engine;
    private final Executor io;
    private final Executor core;
    private final Executor main;
    private final AtomicLong generation;
    /** Lectura que ya dio su veredicto. Solo en el hilo del núcleo. */
    private long finishedScan = -1;

    private ViewState state = ViewState.home(0, ViewState.Notice.NONE);
    private View view;

    /**
     * @param requests contador de peticiones de la sesión de `engine`; lo
     *     comparten todos los estados que usan esa sesión
     * @param io lecturas de archivos, que pueden tardar
     * @param core único hilo que llama al núcleo, en orden
     * @param main hilo principal
     */
    Presenter(Engine engine, AtomicLong requests, Executor io, Executor core, Executor main) {
        this.engine = engine;
        this.generation = requests;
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

    /**
     * La pantalla se cierra y no vuelve. Si su petición sigue vigente, olvida
     * el veredicto y vacía el núcleo. Si otra pantalla ha pedido algo después,
     * el núcleo es de ella, que lo vació al pedirlo: aquí no se toca.
     */
    void close() {
        if (current(state.ticket)) {
            home();
        }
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
                        bytes = source.read(engine.fileLimit());
                    } catch (IOException e) {
                        bytes = null;
                    }
                    byte[] read = bytes;
                    core.execute(() -> verify(ticket, read));
                });
    }

    /** Píxeles que el núcleo admite en una imagen de la cámara. */
    int pixelLimit() {
        return engine.pixelLimit();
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
        ScanEvent event;
        try {
            event = ScanEvent.parse(engine.scanFrame(width, height, luma));
        } catch (RuntimeException e) {
            event = ScanEvent.complete(Report.rejected(Report.INTERNAL));
        }
        ScanEvent read = event;
        if (event.status == ScanEvent.Status.COMPLETE) {
            // El veredicto ya está en el núcleo: no se analiza ninguna imagen más.
            finishedScan = ticket;
        }
        if (event.status != ScanEvent.Status.IDLE) {
            main.execute(() -> scanned(ticket, read));
        }
    }

    /**
     * La persona escribe o corrige la referencia que le dictan. El resultado
     * de un cotejo anterior deja de estar a la vista: era de otra referencia.
     */
    void reference(String typed) {
        if (state.verified() && !typed.equals(state.reference)) {
            show(state.typed(typed));
        }
    }

    /** Coteja la referencia escrita con la del recibo a la vista. */
    void compare() {
        if (!state.verified() || state.reference.trim().isEmpty()) {
            return;
        }
        long ticket = state.ticket;
        String reference = state.reference;
        core.execute(
                () -> {
                    if (!current(ticket)) {
                        return;
                    }
                    Comparison result;
                    try {
                        result = Comparison.parse(engine.compare(reference));
                    } catch (RuntimeException e) {
                        result = Comparison.failed(Report.INTERNAL);
                    }
                    Comparison compared = result;
                    main.execute(() -> compared(ticket, reference, compared));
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
        Report report;
        try {
            report = bytes == null ? null : Report.parse(engine.openFile(bytes));
        } catch (RuntimeException e) {
            report = Report.rejected(Report.INTERNAL);
        }
        Report verdict = report;
        main.execute(() -> verified(ticket, verdict));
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
        if (event.status != ScanEvent.Status.COMPLETE && event.sameProgress(state.progress)) {
            // La misma trama vista otra vez: nada nuevo que pintar ni que anunciar.
            return;
        }
        show(
                event.status == ScanEvent.Status.COMPLETE
                        ? state.result(event.report)
                        : state.scanning(event));
    }

    /** El resultado solo vale para la referencia que sigue escrita. */
    private void compared(long ticket, String reference, Comparison result) {
        if (current(ticket) && state.verified() && state.reference.equals(reference)) {
            show(state.compared(result));
        }
    }
}
