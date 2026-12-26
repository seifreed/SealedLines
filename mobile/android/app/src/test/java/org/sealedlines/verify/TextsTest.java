package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import org.junit.jupiter.api.Test;

class TextsTest {
    /** Recurso de texto con ese nombre, como lo escribe `res/values/strings.xml`. */
    private static int named(String name) {
        try {
            return R.string.class.getField(name).getInt(null);
        } catch (ReflectiveOperationException e) {
            return fail("No hay ningún texto «" + name + "»", e);
        }
    }

    /** Lo que {@link Texts} da para una línea de `codes.txt`: «clase código». */
    private static int resource(String kind, String code) {
        switch (kind) {
            case "rejected":
                return Texts.rejection(code);
            case "notice":
                return Texts.notice(code);
            case "unsupported":
                return Texts.unsupported(code);
            default:
                return fail("Clase desconocida: " + kind);
        }
    }

    /** Prefijo del nombre del recurso de cada clase de código. */
    private static String prefix(String kind) {
        switch (kind) {
            case "rejected":
                return "reject_";
            case "notice":
                return "notice_";
            case "unsupported":
                return "unsupported_";
            default:
                return fail("Clase desconocida: " + kind);
        }
    }

    /**
     * Menor 1 de la auditoría 14: el texto de cada código es el suyo, el que
     * lleva su nombre, y no solo uno propio. Con dos textos intercambiados la
     * persona leería un motivo que no es.
     */
    @Test
    void everyCodeTheCoreCanSendHasTheTextNamedAfterIt() {
        Set<Integer> resources = new HashSet<>();
        String[] lines = Contract.read("codes.txt").split("\n");

        for (String line : lines) {
            String[] parts = line.split(" ");
            assertEquals(2, parts.length, line);
            int resource = resource(parts[0], parts[1]);

            assertEquals(
                    named(prefix(parts[0]) + parts[1].toLowerCase(Locale.ROOT)), resource, line);
            assertTrue(resources.add(resource), "Texto repetido: " + line);
        }

        assertTrue(lines.length > 0, "El contrato no enumera ningún código");
    }

    /** Los textos genéricos no son el de ningún código. */
    @Test
    void genericTextsBelongToNoCode() {
        for (String line : Contract.read("codes.txt").split("\n")) {
            String[] parts = line.split(" ");
            int resource = resource(parts[0], parts[1]);

            assertNotEquals(R.string.reject_unknown, resource, line);
            assertNotEquals(R.string.notice_unknown, resource, line);
            assertNotEquals(R.string.unsupported_other, resource, line);
        }
    }

    @Test
    void unknownCodesHaveAGenericTextInsteadOfNone() {
        assertEquals(R.string.reject_unknown, Texts.rejection("PROTO_DEL_FUTURO"));
        assertEquals(R.string.reject_unknown, Texts.rejection(""));
        assertEquals(R.string.notice_unknown, Texts.notice("QR_DEL_FUTURO"));
        assertEquals(R.string.unsupported_other, Texts.unsupported("otra"));
    }

    @Test
    void everyHomeNoticeButNoneHasTheTextNamedAfterIt() {
        assertEquals(0, Texts.home(ViewState.Notice.NONE));
        assertEquals(R.string.working, Texts.home(ViewState.Notice.WORKING));
        assertEquals(R.string.file_unreadable, Texts.home(ViewState.Notice.FILE_UNREADABLE));
        assertEquals(R.string.camera_denied, Texts.home(ViewState.Notice.CAMERA_DENIED));
        assertEquals(R.string.camera_unavailable, Texts.home(ViewState.Notice.CAMERA_UNAVAILABLE));
        assertEquals(5, ViewState.Notice.values().length);
    }

    @Test
    void everyComparisonButNoneHasText() {
        assertEquals(0, Texts.comparison(Comparison.NONE));
        assertEquals(
                R.string.compare_matched,
                Texts.comparison(Comparison.parse(Contract.read("compared-matched.json"))));
        assertEquals(
                R.string.reject_proto_compare_mismatch,
                Texts.comparison(Comparison.parse(Contract.read("compared-mismatch.json"))));
        assertEquals(
                R.string.compare_unavailable,
                Texts.comparison(Comparison.parse(Contract.read("compared-unavailable.json"))));
    }

    @Test
    void comparisonThatFailedSaysWhyInsteadOfMatching() {
        assertEquals(
                R.string.reject_mobile_unreadable,
                Texts.comparison(Comparison.failed(Report.UNREADABLE)));
        assertEquals(
                R.string.reject_mobile_internal,
                Texts.comparison(Comparison.failed(Report.INTERNAL)));
    }

    /**
     * Los dos códigos que escribe esta aplicación son los del contrato, letra
     * por letra: el núcleo envía el primero y el segundo no lo envía nunca.
     */
    @Test
    void codesTheAppWritesItselfAreTheOnesOfTheContract() {
        assertEquals("MOBILE_INTERNAL", Report.INTERNAL);
        assertEquals("MOBILE_UNREADABLE", Report.UNREADABLE);
        assertEquals(
                Report.INTERNAL, Report.parse(Contract.read("rejected-internal.json")).code);
        assertEquals(R.string.reject_mobile_internal, Texts.rejection(Report.INTERNAL));
        assertEquals(R.string.reject_mobile_unreadable, Texts.rejection(Report.UNREADABLE));
    }
}
