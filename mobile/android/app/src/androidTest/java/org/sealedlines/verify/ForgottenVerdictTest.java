package org.sealedlines.verify;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assume.assumeNotNull;

import android.Manifest;
import android.content.Intent;
import android.os.Bundle;
import android.os.Parcel;
import android.view.KeyEvent;
import android.view.Surface;
import android.view.View;
import android.view.ViewGroup;
import android.view.autofill.AutofillManager;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.CountDownLatch;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;

/**
 * Hallazgo H6 de la quinta auditoría: al salir del veredicto no queda nada del
 * recibo descifrado, tampoco en las vistas que dejan de verse ni en lo que el
 * sistema guarda de la actividad. Los textos son sintéticos y reconocibles.
 */
public class ForgottenVerdictTest {
    private static final String RECEIPT = "recibo-sintetico-7Q";
    private static final String ALIAS = "Alias-sintetico";
    private static final String MESSAGE = "Mensaje revelado sintetico.";
    private static final String TYPED = "referencia-dictada-sintetica";
    private static final String[] PRIVATE = {RECEIPT, ALIAS, MESSAGE, TYPED};

    private static final String VERIFIED =
            "{\"status\":\"verified\",\"receiptId\":\""
                    + RECEIPT
                    + "\",\"lines\":[{\"position\":1},{\"position\":2,\"alias\":[{\"text\":\""
                    + ALIAS
                    + "\"}],\"text\":[{\"text\":\""
                    + MESSAGE
                    // Con un carácter señalado, el texto está también en lo que
                    // se lee a la accesibilidad.
                    + "\"},{\"code\":\"U+202E\"}]}]}";
    private static final String REJECTED = "{\"status\":\"rejected\",\"code\":\"PROTO_SIGNATURE\"}";
    private static final String DOCUMENT = "interop/01-inicial.slines";

    private final Device device = new Device();
    private final ScriptedEngine engine = new ScriptedEngine(VERIFIED);

    @Before
    public void useScriptedCore() {
        device.use(engine);
    }

    @After
    public void close() {
        CountDownLatch held = engine.held;
        if (held != null) {
            held.countDown();
        }
        device.close();
    }

    /** Veredicto a la vista con la referencia escrita y cotejada. */
    private void openAndCompare() {
        device.view(ForeignDocuments.example(DOCUMENT));
        device.awaitText(R.id.verdict, device.string(R.string.verified_title));
        device.type(R.id.reference_input, TYPED);
        device.click(R.id.compare);
        device.awaitText(R.id.compare_status, device.string(R.string.compare_matched));
        String retained = device.retained();
        for (String text : PRIVATE) {
            assertTrue("El veredicto debe enseñar «" + text + "»", retained.contains(text));
        }
    }

    private void assertNothingRetained() {
        String retained = device.retained();
        for (String text : PRIVATE) {
            assertFalse("Una vista conserva «" + text + "»", retained.contains(text));
        }
        ViewGroup lines = device.activity().findViewById(R.id.lines);
        assertEquals(0, (int) device.onMain(lines::getChildCount));
        assertEquals("", device.text(R.id.compare_status));
    }

    @Test
    public void checkingAnotherDeliveryLeavesNothingOfTheReceiptInAnyView() {
        openAndCompare();

        device.click(R.id.again);

        assertTrue(device.visible(R.id.home));
        assertNothingRetained();
    }

    @Test
    public void backLeavesNothingOfTheReceiptInAnyView() {
        openAndCompare();

        device.instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK);

        device.awaitShown(R.id.home);
        assertNothingRetained();
    }

    @Test
    public void rotatedVerdictIsForgottenTheSameWay() {
        openAndCompare();
        device.rotate(Surface.ROTATION_90);
        device.awaitText(R.id.reference, RECEIPT);

        device.click(R.id.again);

        assertNothingRetained();
    }

    @Test
    public void readingCodesAfterAVerdictStartsWithNothingOfIt() {
        device.instrumentation
                .getUiAutomation()
                .grantRuntimePermission(
                        device.application.getPackageName(), Manifest.permission.CAMERA);
        openAndCompare();
        device.click(R.id.again);

        device.click(R.id.scan_codes);

        assertNothingRetained();
    }

    /** El archivo nuevo aún se está comprobando: del anterior ya no queda nada. */
    @Test
    public void documentOfferedOverAVerdictLeavesNothingOfItWhileItIsChecked() {
        openAndCompare();
        MainActivity activity = device.activity();
        engine.held = new CountDownLatch(1);
        engine.file = REJECTED;
        Intent another =
                new Intent(Intent.ACTION_VIEW)
                        .setData(ForeignDocuments.example(DOCUMENT))
                        .setClass(activity, MainActivity.class);

        device.instrumentation.runOnMainSync(() -> activity.startActivity(another));

        device.awaitText(R.id.home_status, device.string(R.string.working));
        assertNothingRetained();
        engine.held.countDown();
        device.awaitText(R.id.verdict, device.string(R.string.rejected_title));
        assertNothingRetained();
    }

    /** La vista del veredicto no depende de que alguien la vacíe entre dos informes. */
    @Test
    public void rejectionPaintedOverACheckedDeliveryKeepsNothingOfIt() {
        openAndCompare();
        MainActivity activity = device.activity();

        device.instrumentation.runOnMainSync(
                () ->
                        new ReportView(
                                        activity.findViewById(R.id.result),
                                        activity.getLayoutInflater(),
                                        typed -> {})
                                .show(Report.parse(REJECTED), "", Comparison.NONE));

        assertNothingRetained();
    }

    /**
     * El autorrelleno del sistema recibe la estructura de la pantalla, con su
     * texto, en cuanto una vista abre una sesión: aquí ninguna puede. La
     * prueba solo dice algo en un dispositivo que tiene autorrelleno.
     */
    @Test
    public void noViewOfTheVerdictCanOpenAnAutofillSession() {
        assumeNotNull(device.application.getSystemService(AutofillManager.class));
        openAndCompare();

        int withAutofill =
                device.onMain(
                        () -> {
                            View input = device.activity().findViewById(R.id.reference_input);
                            assertTrue(input.requestFocus());
                            return autofillManagers(device.activity().getWindow().getDecorView());
                        });

        assertEquals(0, withAutofill);
    }

    /** Vistas de ese árbol cuyo contexto les da un gestor de autorrelleno. */
    private static int autofillManagers(View view) {
        int count = view.getContext().getSystemService(AutofillManager.class) == null ? 0 : 1;
        if (view instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) view;
            for (int i = 0; i < group.getChildCount(); i++) {
                count += autofillManagers(group.getChildAt(i));
            }
        }
        return count;
    }

    /** Lo que el sistema guarda de la actividad para recrearla no lleva nada del recibo. */
    @Test
    public void savedStateOfTheActivityCarriesNothingOfTheReceipt() {
        openAndCompare();
        MainActivity activity = device.activity();

        byte[] saved =
                device.onMain(
                        () -> {
                            Bundle state = new Bundle();
                            device.instrumentation.callActivityOnSaveInstanceState(
                                    activity, state);
                            Parcel parcel = Parcel.obtain();
                            try {
                                state.writeToParcel(parcel, 0);
                                return parcel.marshall();
                            } finally {
                                parcel.recycle();
                            }
                        });

        assertTrue("El sistema debe guardar algo de la actividad", saved.length > 0);
        for (String text : PRIVATE) {
            assertFalse(text, contains(saved, text.getBytes(StandardCharsets.UTF_16LE)));
            assertFalse(text, contains(saved, text.getBytes(StandardCharsets.UTF_8)));
        }
    }

    private static boolean contains(byte[] haystack, byte[] needle) {
        for (int start = 0; start + needle.length <= haystack.length; start++) {
            int matched = 0;
            while (matched < needle.length && haystack[start + matched] == needle[matched]) {
                matched++;
            }
            if (matched == needle.length) {
                return true;
            }
        }
        return false;
    }
}
