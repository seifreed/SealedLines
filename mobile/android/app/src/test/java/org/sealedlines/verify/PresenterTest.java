package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.Queue;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Test;

/**
 * El estado de la aplicación con hilos de pega que solo avanzan cuando la
 * prueba lo dice: así se reproduce cada orden de llegada de los resultados.
 */
class PresenterTest {
    private static final byte[] FILE = {1, 2, 3};
    private static final byte[] LUMA = {0};
    private static final int FILE_LIMIT = 4096;
    private static final int PIXEL_LIMIT = 640 * 480;

    /** Hilo de pega: guarda las tareas y las ejecuta a petición, en orden. */
    private static final class FakeThread implements Executor {
        private final Queue<Runnable> tasks = new ArrayDeque<>();

        @Override
        public void execute(Runnable task) {
            tasks.add(task);
        }

        void run() {
            while (!tasks.isEmpty()) {
                tasks.remove().run();
            }
        }
    }

    /**
     * Núcleo de pega: responde con los ejemplos del contrato, leídos como los
     * lee el verificador de verdad, y anota las llamadas.
     */
    private static final class Engine implements Presenter.Engine {
        final List<String> calls = new ArrayList<>();
        String file = Contract.read("verified.json");
        String frame = Contract.read("scan-partial.json");
        String comparison = Contract.read("compared-matched.json");
        /** Hay un recibo comprobado en la sesión del núcleo. */
        boolean holdsReceipt;
        /** Tramas en la lectura en curso del núcleo. */
        int frames;
        /**
         * Toda llamada al verificador lanza una excepción: `RuntimeException`
         * a secas, que es la que lanza el puente JNI cuando no puede traducir
         * una respuesta. Una más estrecha dejaría pasar un `catch` que no
         * recogiera la de verdad.
         */
        boolean broken;

        @Override
        public int fileLimit() {
            return FILE_LIMIT;
        }

        @Override
        public int pixelLimit() {
            return PIXEL_LIMIT;
        }

        @Override
        public Report openFile(byte[] bytes) {
            calls.add("openFile");
            if (broken) {
                throw new RuntimeException("el núcleo falla");
            }
            frames = 0;
            holdsReceipt = true;
            return Report.parse(file);
        }

        @Override
        public ScanEvent scanFrame(int width, int height, byte[] luma) {
            calls.add("scanFrame");
            if (broken) {
                throw new RuntimeException("el núcleo falla");
            }
            frames++;
            return ScanEvent.parse(frame);
        }

        @Override
        public Comparison compare(String reference) {
            calls.add("compare " + reference);
            if (broken) {
                throw new RuntimeException("el núcleo falla");
            }
            return Comparison.parse(comparison);
        }

        @Override
        public void reset() {
            calls.add("reset");
            holdsReceipt = false;
            frames = 0;
        }
    }

    /** Pantalla de pega: anota cada estado que se le pide pintar. */
    private static final class Screen implements Presenter.View {
        final List<ViewState> rendered = new ArrayList<>();

        @Override
        public void render(ViewState state) {
            rendered.add(state);
        }

        ViewState last() {
            return rendered.get(rendered.size() - 1);
        }
    }

    private final Engine engine = new Engine();
    private final FakeThread io = new FakeThread();
    private final FakeThread core = new FakeThread();
    private final FakeThread main = new FakeThread();
    private final AtomicLong requests = new AtomicLong();
    private final Presenter presenter = new Presenter(engine, requests, io, core, main);
    private final Screen screen = new Screen();

    /** Deja que todos los hilos terminen lo pendiente. */
    private void settle() {
        while (!io.tasks.isEmpty() || !core.tasks.isEmpty() || !main.tasks.isEmpty()) {
            io.run();
            core.run();
            main.run();
        }
    }

    private void openAndVerify() {
        presenter.open(limit -> FILE);
        settle();
    }

    @Test
    void fileReadFailureReportsOnlyItsClosedDiagnosticCode() {
        List<NativeDiagnostics.Event> events = new ArrayList<>();
        Presenter observed =
                new Presenter(engine, requests, io, core, main, events::add);
        observed.open(
                limit -> {
                    throw new IOException("PRIVATE_DOCUMENT_CONTENT");
                });
        settle();

        assertEquals(List.of(NativeDiagnostics.Event.DOCUMENT_READ_FAILED), events);
        assertFalse(events.toString().contains("PRIVATE_DOCUMENT_CONTENT"));
    }

    private ViewState.Screen shown() {
        return presenter.state().screen;
    }

    // --- Archivo ----------------------------------------------------------

    @Test
    void startsAtHomeWithoutNotice() {
        presenter.attach(screen);

        assertEquals(ViewState.Screen.HOME, screen.last().screen);
        assertEquals(ViewState.Notice.NONE, screen.last().notice);
    }

    @Test
    void openingAFileSaysItIsWorkingAndThenShowsTheVerdict() {
        presenter.attach(screen);

        presenter.open(limit -> FILE);

        assertEquals(ViewState.Notice.WORKING, screen.last().notice);
        settle();
        assertEquals(ViewState.Screen.RESULT, screen.last().screen);
        assertEquals(Report.Status.VERIFIED, screen.last().report.status);
        assertEquals(Comparison.Status.NONE, screen.last().comparison.status);
    }

    @Test
    void rejectedFileShowsTheRejection() {
        engine.file = Contract.read("rejected.json");

        openAndVerify();

        assertEquals(ViewState.Screen.RESULT, shown());
        assertEquals("PROTO_FORMAT", presenter.state().report.code);
    }

    /**
     * El aviso es el final de la misma petición, no otra nueva: conserva su
     * identificador y el núcleo no se vacía por segunda vez (auditoría 16,
     * mutante N31).
     */
    @Test
    void fileThatCannotBeReadReturnsHomeWithoutAskingTheCore() {
        presenter.open(
                limit -> {
                    throw new IOException("sin permiso");
                });
        long ticket = presenter.state().ticket;
        settle();

        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals(ViewState.Notice.FILE_UNREADABLE, presenter.state().notice);
        assertEquals(ticket, presenter.state().ticket);
        assertEquals(List.of("reset"), engine.calls);
    }

    @Test
    void everyNewRequestEmptiesTheCoreFirst() {
        openAndVerify();
        engine.calls.clear();

        presenter.open(limit -> FILE);
        settle();

        assertEquals(List.of("reset", "openFile"), engine.calls);
    }

    @Test
    void resetRunsOnTheCoreExecutor() {
        presenter.scan();

        assertTrue(engine.calls.isEmpty());
        assertEquals(1, core.tasks.size());
        core.run();
        assertEquals(List.of("reset"), engine.calls);
    }

    @Test
    void scanProgressRunsOnTheMainExecutor() {
        presenter.attach(screen);
        presenter.scan();
        core.run();
        screen.rendered.clear();

        presenter.frame(presenter.state().ticket, 1, 1, LUMA);

        assertTrue(screen.rendered.isEmpty());
        assertEquals(1, main.tasks.size());
        main.run();
        assertEquals(ViewState.Screen.SCAN, screen.last().screen);
        assertEquals(1, screen.rendered.size());
    }

    // --- Hallazgo 23: resultados atrasados --------------------------------

    @Test
    void lateVerdictDoesNotCloseTheCodeReader() {
        presenter.open(limit -> FILE);
        io.run();
        core.run();

        presenter.scan();
        settle();

        assertEquals(ViewState.Screen.SCAN, shown());
        assertNull(presenter.state().report);
    }

    @Test
    void lateVerdictLeavesNoReceiptInTheCore() {
        presenter.open(limit -> FILE);
        io.run();
        core.run();
        assertTrue(engine.holdsReceipt);

        presenter.home();
        settle();

        assertFalse(engine.holdsReceipt);
        assertEquals("reset", engine.calls.get(engine.calls.size() - 1));
    }

    @Test
    void fileStillBeingReadWhenThePersonLeavesIsNeverGivenToTheCore() {
        presenter.open(limit -> FILE);
        io.run();

        presenter.home();
        settle();

        assertFalse(engine.calls.contains("openFile"));
        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals(ViewState.Notice.NONE, presenter.state().notice);
    }

    @Test
    void lateVerdictOfAFirstFileDoesNotReplaceTheSecond() {
        presenter.attach(screen);
        presenter.open(limit -> FILE);
        io.run();
        core.run();
        engine.file = Contract.read("rejected.json");

        presenter.open(limit -> FILE);
        settle();

        assertEquals("PROTO_FORMAT", presenter.state().report.code);
        // El veredicto del primero ya esperaba su turno: no llega a pintarse ni un momento.
        for (ViewState painted : screen.rendered) {
            if (painted.report != null) {
                assertEquals("PROTO_FORMAT", painted.report.code);
            }
        }
    }

    @Test
    void lateReadFailureDoesNotDisturbTheCodeReader() {
        presenter.open(
                limit -> {
                    throw new IOException("lento y roto");
                });

        presenter.scan();
        settle();

        assertEquals(ViewState.Screen.SCAN, shown());
    }

    @Test
    void verdictThatArrivesWhileTheScreenRotatesIsPaintedOnTheNewScreen() {
        presenter.attach(screen);
        presenter.open(limit -> FILE);
        presenter.detach();

        settle();
        Screen rotated = new Screen();
        presenter.attach(rotated);

        assertEquals(1, rotated.rendered.size());
        assertEquals(ViewState.Screen.RESULT, rotated.last().screen);
        assertEquals(Report.Status.VERIFIED, rotated.last().report.status);
        assertEquals(ViewState.Notice.WORKING, screen.last().notice);
    }

    // --- Cámara -----------------------------------------------------------

    @Test
    void readingShowsProgressFrameByFrame() {
        presenter.scan();
        long ticket = presenter.state().ticket;
        settle();

        presenter.frame(ticket, 1, 1, LUMA);
        settle();

        assertEquals(ViewState.Screen.SCAN, shown());
        assertEquals(ScanEvent.Status.PARTIAL, presenter.state().progress.status);
        assertEquals(1, presenter.state().progress.received);

        engine.frame = "{\"status\":\"partial\",\"received\":2,\"total\":8}";
        presenter.frame(ticket, 1, 1, LUMA);
        settle();

        assertEquals(2, presenter.state().progress.received);
        assertEquals(2, engine.frames);
    }

    @Test
    void imageWithoutCodesKeepsTheLastProgress() {
        presenter.scan();
        long ticket = presenter.state().ticket;
        presenter.frame(ticket, 1, 1, LUMA);
        settle();
        ViewState progress = presenter.state();
        engine.frame = Contract.read("scan-idle.json");

        presenter.frame(ticket, 1, 1, LUMA);
        settle();

        assertSame(progress, presenter.state());
    }

    @Test
    void noticeIsShownAndTheReadingGoesOn() {
        presenter.scan();
        engine.frame = Contract.read("scan-notice.json");

        presenter.frame(presenter.state().ticket, 1, 1, LUMA);
        settle();

        assertEquals(ViewState.Screen.SCAN, shown());
        assertEquals("QR_IMAGE", presenter.state().progress.code);
    }

    @Test
    void completeTransferShowsItsVerdictAndNoFurtherImageIsAnalysed() {
        presenter.scan();
        long ticket = presenter.state().ticket;
        engine.frame = Contract.read("scan-complete.json");

        presenter.frame(ticket, 1, 1, LUMA);
        presenter.frame(ticket, 1, 1, LUMA);
        settle();

        assertEquals(ViewState.Screen.RESULT, shown());
        assertEquals(Report.Status.VERIFIED, presenter.state().report.status);
        assertEquals(1, engine.calls.stream().filter("scanFrame"::equals).count());
    }

    @Test
    void imageOfACancelledReadingNeverReachesTheCore() {
        presenter.scan();
        long cancelled = presenter.state().ticket;
        presenter.home();
        settle();

        presenter.frame(cancelled, 1, 1, LUMA);
        settle();

        assertFalse(engine.calls.contains("scanFrame"));
        assertEquals(ViewState.Screen.HOME, shown());
    }

    @Test
    void progressOfACancelledReadingDoesNotReopenTheReader() {
        presenter.scan();
        long cancelled = presenter.state().ticket;
        presenter.frame(cancelled, 1, 1, LUMA);

        presenter.home();
        settle();

        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals(0, engine.frames);
    }

    /**
     * Auditoría 15, A-N1: la petición nueva invalida la lectura antes de
     * encolar el vaciado. El hilo del núcleo de esta prueba ejecuta cada tarea
     * en cuanto la recibe y, nada más terminarla, entrega una imagen de la
     * lectura abierta, como haría una que la cámara ya había encolado detrás.
     * Si el vaciado se encolara antes de invalidar, esa imagen aún sería de la
     * petición vigente: el núcleo la analizaría después de vaciarse y dejaría
     * una trama en la sesión de la petición siguiente.
     */
    @Test
    void requestIsInvalidatedBeforeTheCoreIsEmptiedForTheNextOne() {
        Presenter[] reader = new Presenter[1];
        long[] reading = {-1};
        Executor eager =
                task -> {
                    task.run();
                    reader[0].frame(reading[0], 1, 1, LUMA);
                };
        reader[0] = new Presenter(engine, requests, io, eager, main);
        reader[0].scan();
        reading[0] = reader[0].state().ticket;
        engine.calls.clear();

        reader[0].home();

        assertEquals(List.of("reset"), engine.calls);
        assertEquals(0, engine.frames);
    }

    /**
     * Auditoría 16, A16-N2: el vaciado de una petición nueva se encola en el
     * hilo del núcleo, no se llama en el acto desde el principal. La prueba de
     * arriba no lo distingue, porque su hilo del núcleo ejecuta cada tarea al
     * recibirla. Llamado en el acto, el vaciado se adelantaría a una imagen
     * que el hilo del núcleo ya hubiera aceptado, y esa imagen dejaría una
     * trama en la sesión de la petición siguiente.
     */
    @Test
    void coreIsEmptiedOnItsOwnThreadNotOnTheOneThatAsks() {
        presenter.scan();

        assertEquals(List.of(), engine.calls);

        core.run();

        assertEquals(List.of("reset"), engine.calls);
    }

    /**
     * Auditoría 16, A16-N2: `frame` se llama en el hilo del núcleo, y lo que
     * lee no toca el estado ni la pantalla hasta que el hilo principal lo
     * recoge. Ni el progreso ni el veredicto de una lectura.
     */
    @Test
    void whatTheCameraReadsIsPaintedOnTheMainThreadNotOnTheOneOfTheCore() {
        presenter.attach(screen);
        presenter.scan();
        long ticket = presenter.state().ticket;
        settle();
        ViewState reading = presenter.state();
        int painted = screen.rendered.size();

        presenter.frame(ticket, 1, 1, LUMA);

        assertSame(reading, presenter.state());
        assertEquals(painted, screen.rendered.size());

        main.run();

        assertEquals(painted + 1, screen.rendered.size());
        assertEquals(1, screen.last().progress.received);

        engine.frame = Contract.read("scan-complete.json");
        presenter.frame(ticket, 1, 1, LUMA);

        assertEquals(ViewState.Screen.SCAN, shown());
        assertEquals(painted + 1, screen.rendered.size());

        main.run();

        assertEquals(ViewState.Screen.RESULT, screen.last().screen);
    }

    /** Cancelar y volver a leer: el progreso de la lectura anterior no es de la nueva. */
    @Test
    void progressOfAnEarlierReadingIsNotPaintedInTheNextOne() {
        presenter.scan();
        long earlier = presenter.state().ticket;
        settle();
        presenter.frame(earlier, 1, 1, LUMA);

        presenter.scan();
        ViewState next = presenter.state();
        settle();

        assertSame(next, presenter.state());
        assertSame(ScanEvent.WAITING, presenter.state().progress);
    }

    @Test
    void rotatingDuringAReadingKeepsItsRequestAndItsProgress() {
        presenter.attach(screen);
        presenter.scan();
        long ticket = presenter.state().ticket;
        presenter.frame(ticket, 1, 1, LUMA);
        settle();
        engine.calls.clear();

        presenter.detach();
        Screen rotated = new Screen();
        presenter.attach(rotated);

        assertEquals(ViewState.Screen.SCAN, rotated.last().screen);
        assertEquals(ticket, rotated.last().ticket);
        assertEquals(1, rotated.last().progress.received);
        assertTrue(engine.calls.isEmpty());
    }

    @Test
    void cameraFailureReturnsHomeWithItsNotice() {
        presenter.scan();

        presenter.cameraUnavailable(presenter.state().ticket);

        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals(ViewState.Notice.CAMERA_UNAVAILABLE, presenter.state().notice);
    }

    /** La lectura terminó con su veredicto: un fallo tardío de su cámara no lo borra. */
    @Test
    void cameraFailureAfterTheVerdictOfItsReadingKeepsTheVerdict() {
        presenter.scan();
        long ticket = presenter.state().ticket;
        engine.frame = Contract.read("scan-complete.json");
        presenter.frame(ticket, 1, 1, LUMA);
        settle();
        ViewState verdict = presenter.state();

        presenter.cameraUnavailable(ticket);
        settle();

        assertSame(verdict, presenter.state());
        assertEquals(ViewState.Screen.RESULT, shown());
    }

    @Test
    void cameraFailureOfAnEarlierReadingIsIgnored() {
        presenter.scan();
        long earlier = presenter.state().ticket;
        presenter.home();
        presenter.scan();

        presenter.cameraUnavailable(earlier);

        assertEquals(ViewState.Screen.SCAN, shown());
    }

    @Test
    void deniedPermissionIsExplainedAtHome() {
        presenter.cameraDenied();

        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals(ViewState.Notice.CAMERA_DENIED, presenter.state().notice);
    }

    @Test
    void leavingTheForegroundEndsTheReading() {
        presenter.scan();

        presenter.leave();
        settle();

        assertEquals(ViewState.Screen.HOME, shown());
        // Uno al empezar la lectura y otro al salir: el núcleo queda vacío.
        assertEquals(List.of("reset", "reset"), engine.calls);
    }

    @Test
    void leavingTheForegroundKeepsTheVerdict() {
        openAndVerify();
        ViewState verdict = presenter.state();

        presenter.leave();

        assertSame(verdict, presenter.state());
    }

    // --- Cotejo -----------------------------------------------------------

    @Test
    void matchingReferenceIsShownNextToTheVerdict() {
        openAndVerify();
        Report report = presenter.state().report;

        presenter.reference(" referencia ");
        presenter.compare();
        settle();

        assertEquals(Comparison.Status.MATCHED, presenter.state().comparison.status);
        assertSame(report, presenter.state().report);
        assertTrue(engine.calls.contains("compare  referencia "));
    }

    @Test
    void differentReferenceIsAMismatch() {
        openAndVerify();
        engine.comparison = Contract.read("compared-mismatch.json");

        presenter.reference("otra");
        presenter.compare();
        settle();

        assertEquals(Comparison.Status.MISMATCH, presenter.state().comparison.status);
        assertEquals("PROTO_COMPARE_MISMATCH", presenter.state().comparison.code);
    }

    @Test
    void blankReferenceIsNotCompared() {
        openAndVerify();
        engine.calls.clear();

        presenter.reference("  \n");
        presenter.compare();
        settle();

        assertTrue(engine.calls.isEmpty());
        assertEquals(Comparison.Status.NONE, presenter.state().comparison.status);
    }

    @Test
    void nothingIsComparedWithoutACheckedDelivery() {
        engine.file = Contract.read("rejected.json");
        openAndVerify();
        engine.calls.clear();

        presenter.reference("referencia");
        presenter.compare();
        settle();

        assertTrue(engine.calls.isEmpty());
    }

    @Test
    void lateComparisonIsNotShownAfterLeavingTheVerdict() {
        openAndVerify();
        presenter.reference("referencia");
        presenter.compare();
        core.run();

        presenter.home();
        settle();

        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals(Comparison.Status.NONE, presenter.state().comparison.status);
    }

    @Test
    void comparisonAskedBeforeLeavingNeverReachesTheCoreAfterwards() {
        openAndVerify();
        engine.calls.clear();

        presenter.reference("referencia");
        presenter.compare();
        presenter.home();
        settle();

        assertEquals(List.of("reset"), engine.calls);
    }

    @Test
    void comparisonIsForTheReferenceThatIsWritten() {
        openAndVerify();
        presenter.reference("una");
        presenter.compare();
        settle();
        assertEquals(Comparison.Status.MATCHED, presenter.state().comparison.status);

        presenter.reference("otra");

        assertEquals("otra", presenter.state().reference);
        assertEquals(Comparison.Status.NONE, presenter.state().comparison.status);
    }

    @Test
    void writingTheSameReferenceAgainKeepsItsComparison() {
        openAndVerify();
        presenter.reference("una");
        presenter.compare();
        settle();
        ViewState compared = presenter.state();

        presenter.reference("una");

        assertSame(compared, presenter.state());
    }

    @Test
    void comparisonOfAReferenceCorrectedMeanwhileIsNotShown() {
        openAndVerify();
        presenter.reference("una");
        presenter.compare();
        core.run();

        presenter.reference("otra");
        settle();

        assertEquals("otra", presenter.state().reference);
        assertEquals(Comparison.Status.NONE, presenter.state().comparison.status);
    }

    /** Hallazgo 24 de la cuarta auditoría: al girar siguen juntos referencia y cotejo. */
    @Test
    void rotatingKeepsTheWrittenReferenceNextToItsComparison() {
        openAndVerify();
        presenter.attach(screen);
        presenter.reference("una");
        presenter.compare();
        settle();

        presenter.detach();
        Screen rotated = new Screen();
        presenter.attach(rotated);

        assertEquals("una", rotated.last().reference);
        assertEquals(Comparison.Status.MATCHED, rotated.last().comparison.status);
    }

    @Test
    void referenceIsForgottenWithItsVerdict() {
        openAndVerify();
        presenter.reference("una");

        openAndVerify();

        assertEquals("", presenter.state().reference);
    }

    /**
     * El estado cambia antes de pintarse. El campo de la referencia avisa de
     * cada texto que se le escribe, también del que le escribe la pantalla al
     * pintar: al volver al inicio se vacía, y ese aviso llega con el inicio ya
     * vigente. Si se pintara antes de cambiar el estado, el aviso llegaría con
     * el veredicto aún vigente y lo volvería a pintar encima del inicio.
     */
    @Test
    void stateChangesBeforeItIsPaintedSoTheViewWritingBackCannotBringTheVerdictBack() {
        List<ViewState> painted = new ArrayList<>();
        String[] input = {""};
        presenter.attach(
                state -> {
                    painted.add(state);
                    assertSame(state, presenter.state());
                    if (!input[0].equals(state.reference)) {
                        input[0] = state.reference;
                        presenter.reference(state.reference);
                    }
                });
        openAndVerify();
        presenter.reference("una");
        assertEquals("una", input[0]);

        presenter.home();

        assertEquals(ViewState.Screen.HOME, painted.get(painted.size() - 1).screen);
        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals("", input[0]);
    }

    @Test
    void referenceIsNotKeptWithoutACheckedDelivery() {
        presenter.reference("una");
        assertEquals("", presenter.state().reference);

        engine.file = Contract.read("rejected.json");
        openAndVerify();
        presenter.reference("una");

        assertEquals("", presenter.state().reference);
    }

    @Test
    void comparisonThatCannotBeReadIsAFailureWithItsCode() {
        openAndVerify();
        engine.comparison = "{\"status\":\"matched\",\"otro\":1}";

        presenter.reference("una");
        presenter.compare();
        settle();

        assertEquals(Comparison.Status.FAILED, presenter.state().comparison.status);
        assertEquals(Report.UNREADABLE, presenter.state().comparison.code);
    }

    // --- Respuestas del núcleo que no se entienden o no llegan ------------

    /** Hallazgo 22 de la cuarta auditoría, de punta a punta. */
    @Test
    void verdictWithAnUnreadablePositionIsShownAsARejection() {
        engine.file =
                "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[7,{\"position\":2}]}";

        openAndVerify();

        assertEquals(ViewState.Screen.RESULT, shown());
        assertEquals(Report.Status.REJECTED, presenter.state().report.status);
        assertEquals(Report.UNREADABLE, presenter.state().report.code);
        assertFalse(presenter.state().verified());
    }

    @Test
    void scanAnswerThatCannotBeReadEndsTheReadingWithARejection() {
        presenter.scan();
        long ticket = presenter.state().ticket;
        engine.frame = "{\"status\":\"partial\",\"received\":\"1\",\"total\":8}";

        presenter.frame(ticket, 1, 1, LUMA);
        presenter.frame(ticket, 1, 1, LUMA);
        settle();

        assertEquals(ViewState.Screen.RESULT, shown());
        assertEquals(Report.UNREADABLE, presenter.state().report.code);
        assertEquals(1, engine.calls.stream().filter("scanFrame"::equals).count());
    }

    @Test
    void coreThatFailsOnAFileIsARejectionNotACrash() {
        engine.broken = true;

        openAndVerify();

        assertEquals(ViewState.Screen.RESULT, shown());
        assertEquals(Report.Status.REJECTED, presenter.state().report.status);
        assertEquals(Report.INTERNAL, presenter.state().report.code);
    }

    @Test
    void coreThatFailsOnAnImageEndsTheReadingWithARejection() {
        presenter.scan();
        engine.broken = true;

        presenter.frame(presenter.state().ticket, 1, 1, LUMA);
        settle();

        assertEquals(ViewState.Screen.RESULT, shown());
        assertEquals(Report.INTERNAL, presenter.state().report.code);
    }

    @Test
    void coreThatFailsOnAComparisonIsNeverAMatch() {
        openAndVerify();
        engine.broken = true;

        presenter.reference("una");
        presenter.compare();
        settle();

        assertEquals(Comparison.Status.FAILED, presenter.state().comparison.status);
        assertEquals(Report.INTERNAL, presenter.state().comparison.code);
        assertEquals(Report.Status.VERIFIED, presenter.state().report.status);
    }

    // --- Límites del núcleo -----------------------------------------------

    @Test
    void fileIsReadUpToTheLimitOfTheCore() {
        int[] asked = new int[1];

        presenter.open(
                limit -> {
                    asked[0] = limit;
                    return FILE;
                });
        settle();

        assertEquals(FILE_LIMIT, asked[0]);
    }

    @Test
    void pixelLimitOfferedToTheCameraIsTheOneOfTheCore() {
        assertEquals(PIXEL_LIMIT, presenter.pixelLimit());
    }

    /** Hallazgo 24 de la cuarta auditoría: la misma trama no se anuncia dos veces. */
    @Test
    void sameProgressSeenAgainIsNotPaintedAgain() {
        presenter.attach(screen);
        presenter.scan();
        long ticket = presenter.state().ticket;
        presenter.frame(ticket, 1, 1, LUMA);
        settle();
        int painted = screen.rendered.size();

        presenter.frame(ticket, 1, 1, LUMA);
        presenter.frame(ticket, 1, 1, LUMA);
        settle();

        assertEquals(painted, screen.rendered.size());
    }

    @Test
    void sameNoticeSeenAgainIsNotPaintedAgain() {
        presenter.attach(screen);
        presenter.scan();
        long ticket = presenter.state().ticket;
        engine.frame = Contract.read("scan-notice.json");
        presenter.frame(ticket, 1, 1, LUMA);
        settle();
        int painted = screen.rendered.size();

        presenter.frame(ticket, 1, 1, LUMA);
        settle();

        assertEquals(painted, screen.rendered.size());
    }

    @Test
    void progressAfterANoticeIsPaintedAgain() {
        presenter.attach(screen);
        presenter.scan();
        long ticket = presenter.state().ticket;
        presenter.frame(ticket, 1, 1, LUMA);
        engine.frame = Contract.read("scan-notice.json");
        presenter.frame(ticket, 1, 1, LUMA);
        engine.frame = Contract.read("scan-partial.json");

        presenter.frame(ticket, 1, 1, LUMA);
        settle();

        assertEquals(ScanEvent.Status.PARTIAL, screen.last().progress.status);
    }

    // --- Hallazgo 27: «atrás» ---------------------------------------------

    @Test
    void backFromTheVerdictReturnsHomeAndForgetsIt() {
        openAndVerify();

        assertTrue(presenter.back());
        settle();

        assertEquals(ViewState.Screen.HOME, shown());
        assertNull(presenter.state().report);
        assertFalse(engine.holdsReceipt);
    }

    @Test
    void backFromTheReadingReturnsHome() {
        presenter.scan();

        assertTrue(presenter.back());

        assertEquals(ViewState.Screen.HOME, shown());
    }

    @Test
    void backAtHomeIsLeftToTheSystem() {
        ViewState home = presenter.state();

        assertFalse(presenter.back());

        assertSame(home, presenter.state());
    }

    // --- Auditoría 5: la pantalla que se cierra y la que la sustituye -----

    /** Otra pantalla del mismo proceso: su estado, el mismo núcleo y su contador. */
    private Presenter successor() {
        Presenter next = new Presenter(engine, requests, io, core, main);
        next.home();
        return next;
    }

    @Test
    void closingTheScreenForgetsTheVerdictAndEmptiesTheCore() {
        openAndVerify();

        presenter.close();
        settle();

        assertEquals(ViewState.Screen.HOME, shown());
        assertNull(presenter.state().report);
        assertEquals("", presenter.state().reference);
        assertFalse(engine.holdsReceipt);
    }

    /** Antes de pedir nada, el estado es el de la sesión recién creada: también se cierra. */
    @Test
    void closingAScreenThatNeverAskedAnythingEmptiesTheCoreToo() {
        presenter.close();
        settle();

        assertEquals(List.of("reset"), engine.calls);
        assertEquals(ViewState.Screen.HOME, shown());
    }

    @Test
    void closingAScreenAlreadyReplacedLeavesTheCoreToItsSuccessor() {
        openAndVerify();
        Presenter next = successor();
        next.open(limit -> FILE);
        settle();
        engine.calls.clear();

        presenter.close();
        settle();

        assertEquals(List.of(), engine.calls);
        assertTrue(engine.holdsReceipt);
        assertTrue(next.state().verified());
    }

    @Test
    void fileOfAReplacedScreenNeverReachesTheCoreOfItsSuccessor() {
        presenter.open(limit -> FILE);
        Presenter next = successor();
        settle();

        assertFalse(engine.calls.contains("openFile"));
        assertFalse(engine.holdsReceipt);
        assertEquals(ViewState.Screen.HOME, next.state().screen);
    }

    @Test
    void comparisonOfAReplacedScreenNeverReachesTheCoreOfItsSuccessor() {
        openAndVerify();
        presenter.reference("ref");
        presenter.compare();
        successor();
        settle();

        assertFalse(engine.calls.contains("compare ref"));
    }
    // --- Auditoría 14: lecturas de archivo que nadie espera -----------------

    /** Menor 3: un «Abrir con» tras otro no deja una lectura por intento. */
    @Test
    void fileOfARequestAlreadyReplacedIsNotEvenRead() {
        int[] reads = new int[1];

        presenter.open(
                limit -> {
                    reads[0]++;
                    return FILE;
                });
        presenter.home();
        settle();

        assertEquals(0, reads[0]);
        assertFalse(engine.calls.contains("openFile"));
        assertEquals(ViewState.Notice.NONE, presenter.state().notice);
    }

    /** Menor 3: con todas las lecturas ocupadas, el archivo no se pudo abrir. */
    @Test
    void fileThatNoReaderCanTakeIsAFileThatCouldNotBeOpened() {
        Presenter busy =
                new Presenter(
                        engine,
                        requests,
                        task -> {
                            throw new RejectedExecutionException("todas ocupadas");
                        },
                        core,
                        main);
        busy.attach(screen);

        busy.open(limit -> FILE);
        settle();

        assertEquals(ViewState.Screen.HOME, busy.state().screen);
        assertSame(busy.state(), screen.last());
        assertEquals(ViewState.Notice.FILE_UNREADABLE, busy.state().notice);
        assertFalse(engine.calls.contains("openFile"));
        assertEquals(requests.get(), busy.state().ticket);
    }

    /**
     * Menor 5: el identificador vigente también lo tienen el inicio y el
     * veredicto, y una imagen que llegue con él no abre el lector.
     */
    @Test
    void imageWithTheTicketOfARequestThatIsNotAReadingDoesNotOpenTheReader() {
        presenter.home();
        settle();

        presenter.frame(requests.get(), 1, 1, LUMA);
        settle();

        assertEquals(ViewState.Screen.HOME, shown());

        openAndVerify();
        ViewState verdict = presenter.state();
        presenter.frame(requests.get(), 1, 1, LUMA);
        settle();

        assertSame(verdict, presenter.state());
    }

    /**
     * El cotejo es del recibo con el que se pidió: uno atrasado no se pinta
     * junto a otro recibo aunque la referencia escrita sea la misma.
     */
    @Test
    void lateComparisonIsNotShownNextToAnotherReceiptWithTheSameReference() {
        openAndVerify();
        presenter.reference("referencia");
        presenter.compare();
        core.run();
        Runnable late = main.tasks.remove();

        openAndVerify();
        presenter.reference("referencia");
        late.run();

        assertTrue(presenter.state().verified());
        assertEquals(Comparison.Status.NONE, presenter.state().comparison.status);
    }
}
