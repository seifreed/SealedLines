package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class ComparisonTest {
    @Test
    void sameReferenceMatches() {
        Comparison result = Comparison.parse(Contract.read("compared-matched.json"));

        assertEquals(Comparison.Status.MATCHED, result.status);
        assertEquals("", result.code);
    }

    @Test
    void nothingComparedYetHasNoCode() {
        assertEquals(Comparison.Status.NONE, Comparison.NONE.status);
        assertEquals("", Comparison.NONE.code);
    }

    @Test
    void anotherReferenceIsAMismatchWithItsCode() {
        Comparison result = Comparison.parse(Contract.read("compared-mismatch.json"));

        assertEquals(Comparison.Status.MISMATCH, result.status);
        assertEquals("PROTO_COMPARE_MISMATCH", result.code);
    }

    @Test
    void withoutACheckedReceiptThereIsNothingToCompare() {
        Comparison result = Comparison.parse(Contract.read("compared-unavailable.json"));

        assertEquals(Comparison.Status.UNAVAILABLE, result.status);
        assertEquals("", result.code);
    }

    @ParameterizedTest
    @ValueSource(
            strings = {
                "",
                "no es JSON",
                "{}",
                "{\"status\":\"otro\"}",
                "{\"status\":\"matched\",\"otro\":1}",
                "{\"status\":\"mismatch\"}",
                "{\"status\":\"mismatch\",\"code\":7}",
                "{\"status\":\"mismatch\",\"code\":\"\"}",
                "{\"status\":\"mismatch\",\"code\":\"PROTO_COMPARE_MISMATCH\",\"otro\":1}",
                "{\"status\":\"unavailable\",\"otro\":1}",
                "{\"status\":\"unavailable\",\"code\":\"PROTO_COMPARE_MISMATCH\"}",
                "{\"status\":\"matched\",\"code\":\"PROTO_COMPARE_MISMATCH\"}",
                "{\"status\":7}",
                "[]"
            })
    void whatIsNotUnderstoodIsNeverAMatch(String json) {
        Comparison result = Comparison.parse(json);

        assertEquals(Comparison.Status.FAILED, result.status);
        assertEquals(Report.UNREADABLE, result.code);
    }

    @Test
    void missingAnswerIsNeverAMatch() {
        assertEquals(Comparison.Status.FAILED, Comparison.parse(null).status);
    }
}
