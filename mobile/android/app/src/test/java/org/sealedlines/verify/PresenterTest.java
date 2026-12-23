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
import org.junit.jupiter.api.Test;

/**
 * El estado de la aplicación con hilos de pega que solo avanzan cuando la
 * prueba lo dice: así se reproduce cada orden de llegada de los resultados.
 */
class PresenterTest {
    private static final byte[] FILE = {1, 2, 3};
    private static final byte[] LUMA = {0};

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

    /** Núcleo de pega: responde con los ejemplos del contrato y anota las llamadas. */
    private static final class Engine implements Presenter.Engine {
        final List<String> calls = new ArrayList<>();
        String file = Contract.read("verified.json");
        String frame = Contract.read("scan-partial.json");
        String comparison = Contract.read("compared-matched.json");
        /** Hay un recibo comprobado en la sesión del núcleo. */
        boolean holdsReceipt;
        /** Tramas en la lectura en curso del núcleo. */
        int frames;

        @Override
        public String openFile(byte[] bytes) {
            calls.add("openFile");
            frames = 0;
            holdsReceipt = true;
            return file;
        }

        @Override
        public String scanFrame(int width, int height, byte[] luma) {
            calls.add("scanFrame");
            frames++;
            return frame;
        }

        @Override
        public String compare(String reference) {
            calls.add("compare " + reference);
            return comparison;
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
    private final Presenter presenter = new Presenter(engine, io, core, main);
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
        presenter.open(() -> FILE);
        settle();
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

        presenter.open(() -> FILE);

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

    @Test
    void fileThatCannotBeReadReturnsHomeWithoutAskingTheCore() {
        presenter.open(
                () -> {
                    throw new IOException("sin permiso");
                });
        settle();

        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals(ViewState.Notice.FILE_UNREADABLE, presenter.state().notice);
        assertFalse(engine.calls.contains("openFile"));
    }

    @Test
    void everyNewRequestEmptiesTheCoreFirst() {
        openAndVerify();
        engine.calls.clear();

        presenter.open(() -> FILE);
        settle();

        assertEquals(List.of("reset", "openFile"), engine.calls);
    }

    // --- Hallazgo 23: resultados atrasados --------------------------------

    @Test
    void lateVerdictDoesNotCloseTheCodeReader() {
        presenter.open(() -> FILE);
        io.run();
        core.run();

        presenter.scan();
        settle();

        assertEquals(ViewState.Screen.SCAN, shown());
        assertNull(presenter.state().report);
    }

    @Test
    void lateVerdictLeavesNoReceiptInTheCore() {
        presenter.open(() -> FILE);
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
        presenter.open(() -> FILE);

        presenter.home();
        settle();

        assertFalse(engine.calls.contains("openFile"));
        assertEquals(ViewState.Screen.HOME, shown());
        assertEquals(ViewState.Notice.NONE, presenter.state().notice);
    }

    @Test
    void lateVerdictOfAFirstFileDoesNotReplaceTheSecond() {
        presenter.open(() -> FILE);
        io.run();
        core.run();
        engine.file = Contract.read("rejected.json");

        presenter.open(() -> FILE);
        settle();

        assertEquals("PROTO_FORMAT", presenter.state().report.code);
    }

    @Test
    void lateReadFailureDoesNotDisturbTheCodeReader() {
        presenter.open(
                () -> {
                    throw new IOException("lento y roto");
                });

        presenter.scan();
        settle();

        assertEquals(ViewState.Screen.SCAN, shown());
    }

    @Test
    void verdictThatArrivesWhileTheScreenRotatesIsPaintedOnTheNewScreen() {
        presenter.attach(screen);
        presenter.open(() -> FILE);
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
        assertEquals(0, engine.frames);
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
        assertEquals("reset", engine.calls.get(engine.calls.size() - 1));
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

        presenter.compare(" referencia ");
        settle();

        assertEquals(Comparison.Status.MATCHED, presenter.state().comparison.status);
        assertSame(report, presenter.state().report);
        assertTrue(engine.calls.contains("compare  referencia "));
    }

    @Test
    void differentReferenceIsAMismatch() {
        openAndVerify();
        engine.comparison = Contract.read("compared-mismatch.json");

        presenter.compare("otra");
        settle();

        assertEquals(Comparison.Status.MISMATCH, presenter.state().comparison.status);
        assertEquals("PROTO_COMPARE_MISMATCH", presenter.state().comparison.code);
    }

    @Test
    void blankReferenceIsNotCompared() {
        openAndVerify();
        engine.calls.clear();

        presenter.compare("  \n");
        settle();

        assertTrue(engine.calls.isEmpty());
        assertEquals(Comparison.Status.NONE, presenter.state().comparison.status);
    }

    @Test
    void nothingIsComparedWithoutACheckedDelivery() {
        engine.file = Contract.read("rejected.json");
        openAndVerify();
        engine.calls.clear();

        presenter.compare("referencia");
        settle();

        assertTrue(engine.calls.isEmpty());
    }

    @Test
    void lateComparisonIsNotShownAfterLeavingTheVerdict() {
        openAndVerify();
        presenter.compare("referencia");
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

        presenter.compare("referencia");
        presenter.home();
        settle();

        assertEquals(List.of("reset"), engine.calls);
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
}
