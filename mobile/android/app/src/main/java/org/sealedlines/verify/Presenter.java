package org.sealedlines.verify;

import java.io.IOException;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;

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
 * <p>Una llamada al núcleo que falla es un rechazo con su código, nunca una
 * entrega comprobada ni un cierre del proceso.
 *
 * <p>Salvo {@link #frame}, que se llama en el hilo del núcleo, todo se llama
 * en el hilo principal.
 */
final class Presenter {
    /**
     * El verificador. Cada respuesta llega ya leída: cómo viaja desde el
     * núcleo es cosa de quien lo implementa ({@link NativeEngine}), no de este
     * estado. Ninguna respuesta es `null`. Los dos límites son constantes del
     * núcleo: no tocan su sesión y se pueden pedir en cualquier hilo.
     */
    interface Engine {
        /** Bytes que se leen de un archivo como máximo. */
        int fileLimit();

        /** Píxeles que el lector admite en una imagen de cámara. */
        int pixelLimit();

        /** Veredicto de un archivo de intercambio. */
        Report openFile(byte[] bytes);

        /** Progreso o veredicto tras analizar una imagen de luminancia. */
        ScanEvent scanFrame(int width, int height, byte[] luma);

        /** Coteja la referencia dictada con la del recibo comprobado. */
        Comparison compare(String reference);

        /** Olvida el recibo comprobado y la lectura en curso. */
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
    private final Consumer<NativeDiagnostics.Event> diagnostics;
    private final AtomicLong generation;
    /** Lectura que ya dio su veredicto. Solo en el hilo del núcleo. */
    private long finishedScan = -1;

    private ViewState state = ViewState.home(0, ViewState.Notice.NONE);
    private View view;

    /**
     * @param requests contador de peticiones de la sesión de `engine`; lo
     *     comparten todos los estados que usan esa sesión
     * @param io lecturas de archivos, que pueden tardar; si no admite una
     *     más ({@link RejectedExecutionException}), ese archivo no se pudo
     *     abrir
     * @param core único hilo que llama al núcleo, en orden
     * @param main hilo principal
     */
    Presenter(Engine engine, AtomicLong requests, Executor io, Executor core, Executor main) {
        this(engine, requests, io, core, main, event -> {});
    }

    Presenter(
            Engine engine,
            AtomicLong requests,
            Executor io,
            Executor core,
            Executor main,
            Consumer<NativeDiagnostics.Event> diagnostics) {
        this.engine = engine;
        this.generation = requests;
        this.io = io;
        this.core = core;
        this.main = main;
        this.diagnostics = diagnostics;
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

    /**
     * Lee y comprueba un archivo; mientras, el inicio avisa de que trabaja.
     * Una lectura que al llegarle el turno ya no es la de la petición vigente
     * no empieza: su archivo no lo espera nadie.
     */
    void open(Source source) {
        long ticket = begin(ViewState.Notice.WORKING);
        try {
            io.execute(() -> read(ticket, source));
        } catch (RejectedExecutionException e) {
            // Todas las lecturas admitidas siguen ocupadas con proveedores que
            // no contestan: este archivo no se pudo abrir.
            diagnostics.accept(NativeDiagnostics.Event.READ_QUEUE_REJECTED);
            verified(ticket, null);
        }
    }

    /** En un hilo de lectura: los bytes del archivo, o `null` si no se dejan leer. */
    private void read(long ticket, Source source) {
        if (!current(ticket)) {
            return;
        }
        byte[] bytes;
        try {
            bytes = source.read(engine.fileLimit());
        } catch (IOException e) {
            diagnostics.accept(NativeDiagnostics.Event.DOCUMENT_READ_FAILED);
            bytes = null;
        }
        byte[] read = bytes;
        core.execute(() -> verify(ticket, read));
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
            diagnostics.accept(NativeDiagnostics.Event.CAMERA_UNAVAILABLE);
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
            event = engine.scanFrame(width, height, luma);
        } catch (RuntimeException e) {
            diagnostics.accept(NativeDiagnostics.Event.CORE_FRAME_FAILED);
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

    /**
     * Coteja la referencia escrita con la del recibo a la vista. Solo hay
     * referencia escrita con una entrega comprobada delante
     * ({@link ViewState#reference}).
     */
    void compare() {
        if (state.reference.trim().isEmpty()) {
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
                        result = engine.compare(reference);
                    } catch (RuntimeException e) {
                        diagnostics.accept(NativeDiagnostics.Event.CORE_COMPARISON_FAILED);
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
            report = bytes == null ? null : engine.openFile(bytes);
        } catch (RuntimeException e) {
            diagnostics.accept(NativeDiagnostics.Event.CORE_FILE_FAILED);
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

    /**
     * El identificador vigente no basta: también lo tienen el inicio y el
     * veredicto, y solo una lectura abierta pinta progreso.
     */
    private void scanned(long ticket, ScanEvent event) {
        if (!current(ticket) || state.screen != ViewState.Screen.SCAN) {
            return;
        }
        if (event.sameProgress(state.progress)) {
            // La misma trama vista otra vez: nada nuevo que pintar ni que anunciar. Un
            // veredicto nunca es el progreso que hay pintado.
            return;
        }
        show(
                event.status == ScanEvent.Status.COMPLETE
                        ? state.result(event.report)
                        : state.scanning(event));
    }

    /**
     * El resultado solo vale para la referencia que sigue escrita, que no es
     * vacía: sigue habiendo, por tanto, una entrega comprobada delante.
     */
    private void compared(long ticket, String reference, Comparison result) {
        if (current(ticket) && state.reference.equals(reference)) {
            show(state.compared(result));
        }
    }
}
