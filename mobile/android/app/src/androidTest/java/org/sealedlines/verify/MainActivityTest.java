package org.sealedlines.verify;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotSame;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;
import static org.junit.Assume.assumeTrue;

import android.content.Intent;
import android.os.Build;
import android.view.KeyEvent;
import android.view.Surface;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.EditorInfo;
import android.widget.Spinner;
import android.widget.TextView;
import org.junit.After;
import org.junit.Test;

/**
 * La actividad de verdad en el dispositivo, con sus pantallas, el núcleo por
 * JNI y otra aplicación que le sirve los documentos. Cubre {@link MainActivity},
 * {@link Screens}, {@link ReportView} y {@link BackNavigation}.
 */
public class MainActivityTest {
    /** `receiptId` de `examples/interop/esperado.json`. */
    private static final String RECEIPT_ID = "456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ";

    private static final String INITIAL = "interop/01-inicial.slines";
    /** Dice «verified», pero su primera posición no se entiende. */
    private static final String UNREADABLE =
            "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[7,{\"position\":2}]}";

    private final Device device = new Device();

    @After
    public void close() {
        device.close();
    }

    private void openInitial() {
        device.view(ForeignDocuments.example(INITIAL));
        device.awaitText(R.id.verdict, device.string(R.string.verified_title));
    }

    private void compare(String reference) {
        device.type(R.id.reference_input, reference);
        device.click(R.id.compare);
    }

    // --- Inicio -----------------------------------------------------------

    @Test
    public void startsAtHomeWithoutNoticeOrVerdict() {
        device.launch();

        assertTrue(device.visible(R.id.home));
        assertFalse(device.visible(R.id.home_status));
        assertFalse(device.visible(R.id.scan));
        assertFalse(device.visible(R.id.result));
    }

    // --- Archivo servido por otra aplicación ------------------------------

    @Test
    public void deliveryOfferedByAnotherAppIsCheckedAndShownWithEveryPosition() {
        openInitial();

        assertFalse(device.visible(R.id.home));
        assertEquals(device.string(R.string.verified_body), device.text(R.id.verdict_body));
        assertFalse(device.visible(R.id.verdict_code));
        assertEquals(RECEIPT_ID, device.text(R.id.reference));
        assertEquals("", device.text(R.id.reference_input));
        assertFalse(device.visible(R.id.compare_status));
        ViewGroup lines = device.activity().findViewById(R.id.lines);
        assertEquals(3, (int) device.onMain(lines::getChildCount));
        assertEquals(device.string(R.string.line_private, 1), line(lines, 0, R.id.line_label));
        assertFalse(lineView(lines, 0, R.id.line_text).isShown());
        assertEquals(
                device.string(R.string.line_revealed, 3, "B"), line(lines, 2, R.id.line_label));
        assertEquals("Si haces eso, no vuelvas mañana.", line(lines, 2, R.id.line_text));
    }

    private View lineView(ViewGroup lines, int index, int id) {
        return device.onMain(() -> lines.getChildAt(index).findViewById(id));
    }

    private String line(ViewGroup lines, int index, int id) {
        return device.onMain(
                () -> lines.getChildAt(index).<TextView>findViewById(id).getText().toString());
    }

    @Test
    public void verdictIsThePaneTitleThatAccessibilityAnnounces() {
        openInitial();

        CharSequence title =
                device.onMain(
                        () -> device.activity().findViewById(R.id.result).getAccessibilityPaneTitle());

        assertEquals(device.string(R.string.verified_title), String.valueOf(title));
    }

    /** Hallazgo 23 de la cuarta auditoría, con un proveedor ajeno de verdad. */
    @Test
    public void providerThatThrowsLeavesTheAppRunningAtHomeWithItsNotice() {
        for (String exception :
                new String[] {
                    "IllegalStateException",
                    "IllegalArgumentException",
                    "NullPointerException",
                    "UnsupportedOperationException",
                    "SecurityException"
                }) {
            device.view(ForeignDocuments.throwing(exception));

            device.awaitText(R.id.home_status, device.string(R.string.file_unreadable));
            assertTrue(exception, device.visible(R.id.home));
            assertFalse(exception, device.visible(R.id.result));
        }
    }

    @Test
    public void documentTheProviderDoesNotHaveIsAFileThatCouldNotBeOpened() {
        device.view(ForeignDocuments.missing());

        device.awaitText(R.id.home_status, device.string(R.string.file_unreadable));
    }

    @Test
    public void appStillChecksADeliveryAfterAProviderFailed() {
        device.view(ForeignDocuments.throwing("IllegalStateException"));
        device.awaitText(R.id.home_status, device.string(R.string.file_unreadable));

        openInitial();

        assertEquals(RECEIPT_ID, device.text(R.id.reference));
    }

    @Test
    public void alteredDeliveryIsShownAsRejectedWithItsCode() {
        device.view(ForeignDocuments.altered(INITIAL));

        device.awaitText(R.id.verdict, device.string(R.string.rejected_title));
        assertEquals(
                device.string(R.string.reject_proto_signature), device.text(R.id.verdict_body));
        assertEquals(
                device.string(R.string.error_code, "PROTO_SIGNATURE"),
                device.text(R.id.verdict_code));
        assertFalse(device.visible(R.id.verified));
    }

    @Test
    public void requestIsExplainedAsSomethingThatIsNotADelivery() {
        device.view(ForeignDocuments.example("interop/02-pedir-contexto.slines"));

        device.awaitText(R.id.verdict, device.string(R.string.unsupported_title));
        assertEquals(device.string(R.string.unsupported_request), device.text(R.id.verdict_body));
        assertFalse(device.visible(R.id.verified));
        assertFalse(device.visible(R.id.verdict_code));
    }

    // --- Hallazgo 22: informe que no se entiende entero -------------------

    @Test
    public void reportWithAnUnreadablePositionIsShownAsRejectedNeverAsChecked() {
        device.use(new ScriptedEngine(UNREADABLE));

        device.view(ForeignDocuments.example(INITIAL));

        device.awaitText(R.id.verdict, device.string(R.string.rejected_title));
        assertEquals(
                device.string(R.string.reject_mobile_unreadable), device.text(R.id.verdict_body));
        assertEquals(
                device.string(R.string.error_code, "MOBILE_UNREADABLE"),
                device.text(R.id.verdict_code));
        assertFalse(device.visible(R.id.verified));
        assertFalse(device.visible(R.id.reference));
        assertFalse(device.visible(R.id.compare));
        assertFalse(device.visible(R.id.lines));
    }

    @Test
    public void coreThatFailsIsShownAsRejectedAndTheAppKeepsRunning() {
        device.use(new ScriptedEngine(null));

        device.view(ForeignDocuments.example(INITIAL));

        device.awaitText(R.id.verdict, device.string(R.string.rejected_title));
        assertEquals(
                device.string(R.string.error_code, "MOBILE_INTERNAL"),
                device.text(R.id.verdict_code));
        assertFalse(device.visible(R.id.verified));
    }

    @Test
    public void rejectionAfterACheckedDeliveryHidesTheReceiptThatWasOnScreen() {
        openInitial();
        device.use(new ScriptedEngine(UNREADABLE));
        device.click(R.id.again);

        device.view(ForeignDocuments.example(INITIAL));

        device.awaitText(R.id.verdict, device.string(R.string.rejected_title));
        assertFalse(device.visible(R.id.verified));
    }

    // --- Cotejo -----------------------------------------------------------

    @Test
    public void dictatedReferenceThatMatchesSaysSo() {
        openInitial();

        compare(RECEIPT_ID);

        device.awaitText(R.id.compare_status, device.string(R.string.compare_matched));
    }

    @Test
    public void dictatedReferenceThatDiffersSaysSo() {
        openInitial();

        compare("otra-referencia");

        device.awaitText(
                R.id.compare_status, device.string(R.string.reject_proto_compare_mismatch));
    }

    @Test
    public void doneOnTheKeyboardCompares() {
        openInitial();
        device.type(R.id.reference_input, RECEIPT_ID);

        device.instrumentation.runOnMainSync(
                () ->
                        device.activity()
                                .<TextView>findViewById(R.id.reference_input)
                                .onEditorAction(EditorInfo.IME_ACTION_DONE));

        device.awaitText(R.id.compare_status, device.string(R.string.compare_matched));
    }

    @Test
    public void correctingTheReferenceWithdrawsTheResultOfTheEarlierOne() {
        openInitial();
        compare(RECEIPT_ID);
        device.awaitText(R.id.compare_status, device.string(R.string.compare_matched));

        device.type(R.id.reference_input, RECEIPT_ID + "x");

        assertFalse(device.visible(R.id.compare_status));
        assertEquals("", device.text(R.id.compare_status));
    }

    /** Hallazgo 24 de la cuarta auditoría: giro con el cotejo hecho. */
    @Test
    public void rotatingKeepsTheWrittenReferenceNextToItsComparison() {
        openInitial();
        compare(RECEIPT_ID);
        device.awaitText(R.id.compare_status, device.string(R.string.compare_matched));
        MainActivity before = device.activity();

        device.rotate(Surface.ROTATION_90);

        assertNotSame(before, device.activity());
        device.awaitText(R.id.verdict, device.string(R.string.verified_title));
        assertEquals(RECEIPT_ID, device.text(R.id.reference_input));
        device.awaitText(R.id.compare_status, device.string(R.string.compare_matched));
        assertEquals(RECEIPT_ID, device.text(R.id.reference));
    }

    @Test
    public void rotatingKeepsAMismatchNextToTheReferenceThatCausedIt() {
        openInitial();
        compare("otra-referencia");
        String mismatch = device.string(R.string.reject_proto_compare_mismatch);
        device.awaitText(R.id.compare_status, mismatch);

        device.rotate(Surface.ROTATION_270);

        assertEquals("otra-referencia", device.text(R.id.reference_input));
        device.awaitText(R.id.compare_status, mismatch);
    }

    @Test
    public void rotatingKeepsAReferenceThatHasNotBeenComparedYet() {
        openInitial();
        device.type(R.id.reference_input, "a medias");

        device.rotate(Surface.ROTATION_90);

        assertEquals("a medias", device.text(R.id.reference_input));
        assertFalse(device.visible(R.id.compare_status));
    }

    @Test
    public void rotatingBackAndForthKeepsTheVerdictWithoutAskingTheCoreAgain() {
        ScriptedEngine engine =
                new ScriptedEngine(
                        "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":1}]}");
        device.use(engine);
        device.view(ForeignDocuments.example(INITIAL));
        device.awaitText(R.id.verdict, device.string(R.string.verified_title));
        int resets = engine.resets.get();

        device.rotate(Surface.ROTATION_90);
        device.rotate(Surface.ROTATION_0);

        device.awaitText(R.id.verdict, device.string(R.string.verified_title));
        assertEquals("r", device.text(R.id.reference));
        assertEquals(resets, engine.resets.get());
    }

    @Test
    public void anotherDeliveryStartsWithoutTheReferenceWrittenForTheEarlierOne() {
        openInitial();
        compare(RECEIPT_ID);
        device.awaitText(R.id.compare_status, device.string(R.string.compare_matched));

        device.click(R.id.again);
        assertTrue(device.visible(R.id.home));
        openInitial();

        assertEquals("", device.text(R.id.reference_input));
        assertFalse(device.visible(R.id.compare_status));
    }

    // --- Idioma ------------------------------------------------------------

    /** El selector solo existe donde el sistema guarda el idioma por aplicación. */
    @Test
    public void languageChosenAtHomeRewritesTheScreenInThatLanguage() {
        assumeTrue(Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU);
        device.launch();
        Spinner languages = device.activity().findViewById(R.id.language);
        assertEquals(Languages.count(), (int) device.onMain(languages::getCount));
        assertEquals(0, (int) device.onMain(languages::getSelectedItemPosition));
        int basque = Languages.position("eu");

        device.instrumentation.runOnMainSync(() -> languages.setSelection(basque));

        device.awaitText(R.id.open_file, "Fitxategi bat ireki");
        assertEquals(
                basque,
                (int)
                        device.onMain(
                                () ->
                                        device.activity()
                                                .<Spinner>findViewById(R.id.language)
                                                .getSelectedItemPosition()));
    }

    @Test
    public void languageSelectorIsHiddenWhereTheSystemCannotKeepTheChoice() {
        assumeTrue(Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU);
        device.launch();

        assertFalse(device.visible(R.id.language));
        assertFalse(device.visible(R.id.language_label));
    }

    // --- Otra entrega con la aplicación abierta ---------------------------

    @Test
    public void documentOfferedWhileAVerdictIsOnScreenReplacesIt() {
        openInitial();
        MainActivity activity = device.activity();
        Intent another =
                new Intent(Intent.ACTION_VIEW)
                        .setData(ForeignDocuments.example("interop/03-ampliacion.slines"))
                        .setClass(activity, MainActivity.class);

        device.instrumentation.runOnMainSync(() -> activity.startActivity(another));

        device.awaitText(R.id.verdict, device.string(R.string.unsupported_title));
        assertEquals(device.string(R.string.unsupported_grant), device.text(R.id.verdict_body));
        assertSame(activity, device.activity());
        assertFalse(device.visible(R.id.verified));
    }

    // --- «Atrás» ----------------------------------------------------------

    @Test
    public void backFromTheVerdictReturnsHomeAndForgetsIt() {
        openInitial();
        MainActivity activity = device.activity();

        device.instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK);

        device.awaitShown(R.id.home);
        assertSame(activity, device.activity());
        assertFalse(device.visible(R.id.result));
        assertFalse(device.visible(R.id.home_status));
    }

    @Test
    public void backAtHomeIsLeftToTheSystemAndLeavesTheApp() {
        device.launch();

        device.instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK);

        device.awaitGone();
    }

    @Test
    public void againReturnsHome() {
        openInitial();

        device.click(R.id.again);

        assertTrue(device.visible(R.id.home));
        assertFalse(device.visible(R.id.result));
    }
}
