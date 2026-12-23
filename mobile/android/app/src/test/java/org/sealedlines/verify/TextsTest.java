package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import java.util.HashSet;
import java.util.Set;
import org.junit.jupiter.api.Test;

class TextsTest {
    /** Recurso de una línea de `codes.txt`: «clase código». */
    private static int resource(String line) {
        String[] parts = line.split(" ");
        assertEquals(2, parts.length, line);
        switch (parts[0]) {
            case "rejected":
                assertNotEquals(R.string.reject_unknown, Texts.rejection(parts[1]), line);
                return Texts.rejection(parts[1]);
            case "notice":
                assertNotEquals(R.string.notice_unknown, Texts.notice(parts[1]), line);
                return Texts.notice(parts[1]);
            case "unsupported":
                assertNotEquals(R.string.unsupported_other, Texts.unsupported(parts[1]), line);
                return Texts.unsupported(parts[1]);
            default:
                return fail("Clase desconocida: " + line);
        }
    }

    @Test
    void everyCodeTheCoreCanSendHasItsOwnText() {
        Set<Integer> resources = new HashSet<>();
        String[] lines = Contract.read("codes.txt").split("\n");

        for (String line : lines) {
            assertTrue(resources.add(resource(line)), "Texto repetido: " + line);
        }

        assertTrue(lines.length > 0, "El contrato no enumera ningún código");
    }

    @Test
    void unknownCodesHaveAGenericTextInsteadOfNone() {
        assertEquals(R.string.reject_unknown, Texts.rejection("PROTO_DEL_FUTURO"));
        assertEquals(R.string.reject_unknown, Texts.rejection(""));
        assertEquals(R.string.notice_unknown, Texts.notice("QR_DEL_FUTURO"));
        assertEquals(R.string.unsupported_other, Texts.unsupported("otra"));
    }

    @Test
    void everyHomeNoticeButNoneHasText() {
        for (ViewState.Notice notice : ViewState.Notice.values()) {
            assertEquals(notice == ViewState.Notice.NONE, Texts.home(notice) == 0, notice.name());
        }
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

    @Test
    void answerTheAppCannotReadHasItsOwnTextAndCode() {
        assertEquals(R.string.reject_mobile_unreadable, Texts.rejection(Report.UNREADABLE));
        assertNotEquals(Report.INTERNAL, Report.UNREADABLE);
    }
}
