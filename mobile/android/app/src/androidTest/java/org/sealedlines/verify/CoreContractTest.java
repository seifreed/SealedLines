package org.sealedlines.verify;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import androidx.test.platform.app.InstrumentationRegistry;
import java.io.IOException;
import java.io.InputStream;
import org.junit.After;
import org.junit.Test;

/**
 * El núcleo Rust de verdad, cargado por JNI en el dispositivo, con los
 * ejemplos públicos de `examples/` y el `org.json` de la plataforma.
 */
public class CoreContractTest {
    /** `receiptId` de `examples/interop/esperado.json`. */
    private static final String RECEIPT_ID = "456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ";

    private final Context context = InstrumentationRegistry.getInstrumentation().getContext();
    private final Presenter.Engine engine = new NativeEngine();

    private byte[] example(String path) throws IOException {
        try (InputStream input = context.getAssets().open(path)) {
            return BoundedInput.read(input, Core.fileLimit());
        }
    }

    private Report open(String path) throws IOException {
        return Report.parse(engine.openFile(example(path)));
    }

    @After
    public void forget() {
        engine.reset();
    }

    @Test
    public void initialDeliveryIsVerifiedWithItsReferenceAndPositions() throws IOException {
        Report report = open("interop/01-inicial.slines");

        assertEquals(Report.Status.VERIFIED, report.status);
        assertEquals(RECEIPT_ID, report.receiptId);
        assertEquals(3, report.lines.size());
        assertEquals(1, report.revealed());
        assertEquals(
                "Si haces eso, no vuelvas mañana.",
                Shown.of(report.lines.get(2).text, code -> code).text);
    }

    @Test
    public void v2InitialDeliveryShowsTheWholeBucket() throws IOException {
        Report report = open("interop-v2/01-inicial.slines");

        assertEquals(Report.Status.VERIFIED, report.status);
        assertEquals(16, report.lines.size());
    }

    @Test
    public void alteredDeliveryIsRejectedWithACodeThatHasText() throws IOException {
        byte[] altered = example("interop/01-inicial.slines");
        int signature = altered.length - 40;
        altered[signature] = (byte) (altered[signature] == 'A' ? 'B' : 'A');

        Report report = Report.parse(engine.openFile(altered));

        assertEquals(Report.Status.REJECTED, report.status);
        assertEquals("PROTO_SIGNATURE", report.code);
        assertEquals(R.string.reject_proto_signature, Texts.rejection(report.code));
    }

    @Test
    public void requestAndGrantAreNotInitialDeliveries() throws IOException {
        assertEquals("request", open("interop/02-pedir-contexto.slines").kind);
        assertEquals("grant", open("interop/03-ampliacion.slines").kind);
    }

    @Test
    public void dictatedReferenceIsComparedWithTheCheckedReceipt() throws IOException {
        open("interop/01-inicial.slines");

        assertEquals(
                Comparison.Status.MATCHED, Comparison.parse(engine.compare(RECEIPT_ID)).status);
        Comparison other = Comparison.parse(engine.compare("otra-referencia"));
        assertEquals(Comparison.Status.MISMATCH, other.status);
        assertEquals(R.string.reject_proto_compare_mismatch, Texts.rejection(other.code));
    }

    @Test
    public void resetForgetsTheCheckedReceipt() throws IOException {
        open("interop/01-inicial.slines");

        engine.reset();

        assertEquals(
                Comparison.Status.UNAVAILABLE,
                Comparison.parse(engine.compare(RECEIPT_ID)).status);
    }

    @Test
    public void imageWithoutCodesKeepsTheReadingWaiting() {
        byte[] white = new byte[64 * 64];
        java.util.Arrays.fill(white, (byte) 235);

        ScanEvent event = ScanEvent.parse(engine.scanFrame(64, 64, white));

        assertEquals(ScanEvent.Status.IDLE, event.status);
        assertTrue(Core.pixelLimit() >= 64 * 64);
    }
}
