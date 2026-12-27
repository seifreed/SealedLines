package org.sealedlines.verify;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotSame;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;
import static org.junit.Assume.assumeTrue;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.text.Selection;
import android.text.Spannable;
import android.text.Spanned;
import android.text.style.BackgroundColorSpan;
import android.view.Surface;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.Spinner;
import android.widget.TextView;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.concurrent.CountDownLatch;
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

    /** Informe mínimo de una entrega comprobada, para el verificador de pega. */
    private static final String CHECKED =
            "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":1}]}";
    /** Entrega comprobada con caracteres señalados en el alias y en el texto. */
    private static final String MARKED =
            "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":1},"
                    + "{\"position\":2,\"alias\":[{\"text\":\"B\"},{\"code\":\"U+200B\"}],"
                    + "\"text\":[{\"text\":\"abc\"},{\"code\":\"U+202E\"},{\"text\":\"dcba\"}]}]}";
    /** Dice «verified», pero trae el carácter que invierte la lectura, sin señalar. */
    private static final String UNMARKED =
            "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":1,"
                    + "\"alias\":[{\"text\":\"B\"}],\"text\":[{\"text\":\"abc\\u202edcba\"}]}]}";
    /** Rato en el que no debe pasar lo que una prueba descarta. */
    private static final long QUIET_MILLIS = 1_000;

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

    // --- Bloqueante A-B1 de la auditoría 14: la ventana no sale en capturas --

    /** La ventana de la actividad que está delante lleva `FLAG_SECURE`. */
    private boolean secure() {
        return device.onMain(
                () ->
                        (device.activity().getWindow().getAttributes().flags
                                        & WindowManager.LayoutParams.FLAG_SECURE)
                                != 0);
    }

    /**
     * Es lo único que deja el recibo y los mensajes revelados fuera de las
     * capturas, de las grabaciones y de la lista de recientes: vale desde el
     * inicio, antes de que haya nada que enseñar.
     */
    @Test
    public void windowIsKeptOutOfScreenshotsAndRecentsFromTheStart() {
        device.launch();

        assertTrue(secure());
    }

    @Test
    public void windowIsKeptOutOfScreenshotsAndRecentsWithTheVerdictInFront() {
        openInitial();

        assertTrue(secure());
    }

    /** El giro crea otra actividad, con otra ventana: también la lleva. */
    @Test
    public void windowIsStillKeptOutOfScreenshotsAndRecentsAfterRotating() {
        openInitial();
        MainActivity before = device.activity();

        device.rotate(Surface.ROTATION_90);

        assertNotSame(before, device.activity());
        device.awaitText(R.id.verdict, device.string(R.string.verified_title));
        assertTrue(secure());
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

    // --- Caracteres señalados ---------------------------------------------

    private ViewGroup openMarked() {
        device.use(new ScriptedEngine(MARKED));
        device.view(ForeignDocuments.example(INITIAL));
        device.awaitText(R.id.verdict, device.string(R.string.verified_title));
        return device.activity().findViewById(R.id.lines);
    }

    /** Hallazgo 1 de la séptima auditoría. */
    @Test
    public void markedCharactersAreShownAsTheirCodesWithAHighlightAndAName() {
        ViewGroup lines = openMarked();

        assertEquals(
                device.string(R.string.line_revealed, 2, "BU+200B"),
                line(lines, 1, R.id.line_label));
        assertEquals("abcU+202Edcba", line(lines, 1, R.id.line_text));
        TextView text = (TextView) lineView(lines, 1, R.id.line_text);
        Spanned painted = device.onMain(() -> (Spanned) text.getText());
        BackgroundColorSpan[] marks =
                painted.getSpans(0, painted.length(), BackgroundColorSpan.class);
        assertEquals(1, marks.length);
        assertEquals(3, painted.getSpanStart(marks[0]));
        assertEquals(9, painted.getSpanEnd(marks[0]));
        assertEquals(
                "abc" + device.string(R.string.marked_character, "U+202E") + "dcba",
                String.valueOf(device.onMain(text::getContentDescription)));
        TextView label = (TextView) lineView(lines, 1, R.id.line_label);
        Spanned alias = device.onMain(() -> (Spanned) label.getText());
        BackgroundColorSpan[] aliasMarks =
                alias.getSpans(0, alias.length(), BackgroundColorSpan.class);
        assertEquals(1, aliasMarks.length);
        int start = alias.getSpanStart(aliasMarks[0]);
        assertEquals("U+200B", alias.subSequence(start, alias.getSpanEnd(aliasMarks[0])).toString());
        String retained = device.retained();
        assertFalse(retained.contains("\u202e"));
        assertFalse(retained.contains("\u200b"));
    }

    @Test
    public void textWithoutMarkedCharactersHasNoDescriptionOfItsOwn() {
        openInitial();
        ViewGroup lines = device.activity().findViewById(R.id.lines);

        View text = lineView(lines, 2, R.id.line_text);

        assertNull(device.onMain(text::getContentDescription));
    }

    /** El carácter sin señalar no se pinta: la respuesta no se entiende. */
    @Test
    public void answerWithAnUnmarkedCharacterIsNotAVerifiedDelivery() {
        device.use(new ScriptedEngine(UNMARKED));
        device.view(ForeignDocuments.example(INITIAL));

        device.awaitText(R.id.verdict, device.string(R.string.rejected_title));
        assertEquals(
                device.string(R.string.error_code, Report.UNREADABLE),
                device.text(R.id.verdict_code));
        assertFalse(device.retained().contains("\u202e"));
    }

    /** Opcional 8 de la séptima auditoría. */
    @Test
    public void copyingRevealedTextMarksItAsSensitiveAndNeverCarriesTheCharacter() {
        ViewGroup lines = openMarked();
        TextView text = (TextView) lineView(lines, 1, R.id.line_text);
        ClipboardManager clipboard = device.application.getSystemService(ClipboardManager.class);
        // El portapapeles solo se deja leer a la aplicación que tiene el foco.
        device.awaitFocus();
        try {
            boolean copied =
                    device.onMain(
                            () -> {
                                text.requestFocus();
                                Selection.setSelection((Spannable) text.getText(), 2, 11);
                                return text.onTextContextMenuItem(android.R.id.copy);
                            });

            assertTrue(copied);
            ClipData clip = device.onMain(clipboard::getPrimaryClip);
            assertEquals(1, clip.getItemCount());
            assertEquals("cU+202Edc", clip.getItemAt(0).getText().toString());
            assertFalse(clip.getItemAt(0).getText() instanceof Spanned);
            assertTrue(
                    clip.getDescription()
                            .getExtras()
                            .getBoolean("android.content.extra.IS_SENSITIVE"));
            assertEquals("android.content.extra.IS_SENSITIVE", SensitiveTextView.SENSITIVE);
            assertFalse(device.onMain(text::hasSelection));
        } finally {
            device.onMain(
                    () -> {
                        clipboard.clearPrimaryClip();
                        return null;
                    });
        }
    }

    @Test
    public void copyingWithNothingSelectedLeavesTheClipboardAlone() {
        ViewGroup lines = openMarked();
        TextView text = (TextView) lineView(lines, 1, R.id.line_text);
        ClipboardManager clipboard = device.application.getSystemService(ClipboardManager.class);
        device.awaitFocus();
        device.onMain(
                () -> {
                    clipboard.clearPrimaryClip();
                    return null;
                });

        assertTrue(device.onMain(() -> text.onTextContextMenuItem(android.R.id.copy)));

        assertFalse(device.onMain(clipboard::hasPrimaryClip));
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
        // El código está escrito y además a la vista: es lo que la persona dicta a quien le ayuda.
        assertTrue(device.visible(R.id.verdict_code));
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

    /**
     * La actividad está exportada: otra aplicación puede nombrarle una ruta en
     * lugar de entregarle un documento. Una ruta se leería con los permisos de
     * SealedLines Verify, así que no se lee, ni siquiera un archivo propio que
     * contiene una entrega válida.
     */
    @Test
    public void pathNamedByAnotherAppInsteadOfADocumentIsNotRead() throws IOException {
        File own = new File(device.application.getCacheDir(), "entrega.slines");
        try (InputStream example = device.instrumentation.getContext().getAssets().open(INITIAL)) {
            Files.copy(example, own.toPath(), StandardCopyOption.REPLACE_EXISTING);
        }
        try {
            device.view(Uri.fromFile(own));

            device.awaitText(R.id.home_status, device.string(R.string.file_unreadable));
            assertFalse(device.visible(R.id.result));
        } finally {
            assertTrue(own.delete());
        }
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

    /**
     * Auditoría 16: solo «Hecho» coteja. Otra acción del teclado no la atiende
     * la aplicación, y el campo la trata como un salto de línea que no hace
     * nada.
     */
    @Test
    public void anotherKeyboardActionDoesNotCompare() {
        openInitial();
        device.type(R.id.reference_input, RECEIPT_ID);

        device.instrumentation.runOnMainSync(
                () ->
                        device.activity()
                                .<TextView>findViewById(R.id.reference_input)
                                .onEditorAction(EditorInfo.IME_ACTION_GO));

        device.never(
                "una acción del teclado que no es «Hecho» cotejó la referencia",
                QUIET_MILLIS,
                () -> device.activity().findViewById(R.id.compare_status).isShown());
        assertEquals(RECEIPT_ID, device.text(R.id.reference_input));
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
        // Auditoría 16: la pantalla nueva deja el cursor al final de lo
        // escrito, que es por donde la persona sigue escribiendo.
        TextView input = device.activity().findViewById(R.id.reference_input);
        assertEquals("a medias".length(), (int) device.onMain(input::getSelectionStart));
        assertEquals("a medias".length(), (int) device.onMain(input::getSelectionEnd));
    }

    @Test
    public void rotatingBackAndForthKeepsTheVerdictWithoutAskingTheCoreAgain() {
        ScriptedEngine engine = new ScriptedEngine(CHECKED);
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

    // --- «Abrir con» repetido desde la lista de recientes -----------------

    /** Hallazgo 4 de la sexta auditoría: el sistema repite el «Abrir con» ya atendido. */
    @Test
    public void documentReplayedFromRecentsIsNotCheckedAgain() {
        device.viewFromRecents(ForeignDocuments.example(INITIAL));

        assertEquals(
                "La marca de repetido debe llegar a la actividad",
                Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY,
                device.activity().getIntent().getFlags()
                        & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY);
        // Abrir deja el aviso «Comprobando» en el acto: sin él, nada se abrió.
        assertTrue(device.visible(R.id.home));
        assertFalse(device.visible(R.id.home_status));
        device.never(
                "el veredicto cerrado vuelve a aparecer",
                QUIET_MILLIS,
                () -> device.activity().findViewById(R.id.result).isShown());
    }

    /**
     * Auditoría 16: solo «ver» abre un documento. Un `Intent` explícito con
     * otra acción, o sin ninguna, que traiga uno no abre nada. Abrir deja el
     * aviso «Comprobando» en el acto: sin él, nada se abrió.
     */
    private void assertNotOpened(String action) {
        device.hand(action, ForeignDocuments.example(INITIAL));

        assertEquals(
                "La acción debe llegar a la actividad tal como se envió",
                action,
                device.activity().getIntent().getAction());
        assertTrue(device.visible(R.id.home));
        assertFalse(device.visible(R.id.home_status));
        device.never(
                "un documento que no llegó como «Abrir con» se comprobó",
                QUIET_MILLIS,
                () -> device.activity().findViewById(R.id.result).isShown());
    }

    @Test
    public void documentThatComesWithAnotherActionIsNotOpened() {
        assertNotOpened(Intent.ACTION_EDIT);
    }

    @Test
    public void documentThatComesWithoutAnActionIsNotOpened() {
        assertNotOpened(null);
    }

    @Test
    public void documentReplayedFromRecentsThatCanNoLongerBeReadIsNotAnError() {
        device.viewFromRecents(ForeignDocuments.missing());

        assertTrue(device.visible(R.id.home));
        device.never(
                "aparece un aviso de archivo que nadie ha pedido abrir",
                QUIET_MILLIS,
                () -> device.activity().findViewById(R.id.home_status).isShown());
    }

    // --- Permiso de cámara interrumpido -----------------------------------

    /**
     * El sistema entrega una petición de permiso interrumpida como una
     * respuesta sin resultados: es lo que recibe la actividad cuando la
     * petición se retira sin que la persona conteste.
     */
    private void interruptCameraRequest() {
        device.instrumentation.runOnMainSync(
                () ->
                        device.activity()
                                .onRequestPermissionsResult(
                                        MainActivity.REQUEST_CAMERA, new String[0], new int[0]));
        device.instrumentation.waitForIdleSync();
    }

    /** Hallazgo 3 de la sexta auditoría. */
    @Test
    public void cameraRequestThatWasInterruptedIsNotShownAsDenied() {
        device.launch();

        interruptCameraRequest();

        assertTrue(device.visible(R.id.home));
        assertFalse(device.visible(R.id.home_status));
        assertEquals("", device.text(R.id.home_status));
    }

    @Test
    public void cameraRequestInterruptedByADocumentDoesNotStopItsCheck() {
        ScriptedEngine engine = new ScriptedEngine(CHECKED);
        engine.held = new CountDownLatch(1);
        device.use(engine);
        try {
            device.view(ForeignDocuments.example(INITIAL));
            device.awaitText(R.id.home_status, device.string(R.string.working));

            interruptCameraRequest();

            assertEquals(device.string(R.string.working), device.text(R.id.home_status));
        } finally {
            engine.held.countDown();
        }
        device.awaitText(R.id.verdict, device.string(R.string.verified_title));
        assertEquals("r", device.text(R.id.reference));
    }

    @Test
    public void cameraRequestInterruptedOverAVerdictLeavesItOnScreen() {
        openInitial();

        interruptCameraRequest();

        assertTrue(device.visible(R.id.result));
        assertEquals(RECEIPT_ID, device.text(R.id.reference));
    }

    // --- «Atrás» ----------------------------------------------------------

    @Test
    public void backFromTheVerdictReturnsHomeAndForgetsIt() {
        openInitial();
        MainActivity activity = device.activity();

        device.back();

        device.awaitShown(R.id.home);
        assertSame(activity, device.activity());
        assertFalse(device.visible(R.id.result));
        assertFalse(device.visible(R.id.home_status));
    }

    @Test
    public void backAtHomeIsLeftToTheSystemAndLeavesTheApp() {
        device.launch();

        device.back();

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
