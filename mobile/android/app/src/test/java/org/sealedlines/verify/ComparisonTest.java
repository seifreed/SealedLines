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
    }

    @ParameterizedTest
    @ValueSource(strings = {"", "no es JSON", "{}", "{\"status\":\"otro\"}"})
    void whatIsNotUnderstoodIsNeverAMatch(String json) {
        assertEquals(Comparison.Status.UNAVAILABLE, Comparison.parse(json).status);
    }
}
