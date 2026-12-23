package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class ReportTest {
    @Test
    void verifiedDeliveryKeepsReferenceAndEveryPosition() {
        Report report = Report.parse(Contract.read("verified.json"));

        assertEquals(Report.Status.VERIFIED, report.status);
        assertEquals("456Dnf6bUWrnYAxSMNzXhS75-YneQ-iTTXvSJP_k1bQ", report.receiptId);
        assertEquals(3, report.lines.size());
        assertEquals(1, report.revealed());
        assertEquals(2, report.hidden());
    }

    @Test
    void privatePositionHasNeitherAliasNorText() {
        Report.Line line = Report.parse(Contract.read("verified.json")).lines.get(0);

        assertEquals(1, line.position);
        assertFalse(line.revealed());
        assertNull(line.alias);
        assertNull(line.text);
    }

    @Test
    void revealedPositionKeepsTheSignedTextUntouched() {
        Report.Line line = Report.parse(Contract.read("verified.json")).lines.get(2);

        assertEquals(3, line.position);
        assertTrue(line.revealed());
        assertEquals("B", line.alias);
        assertEquals("Si haces eso, no vuelvas mañana.", line.text);
    }

    @Test
    void rejectionCarriesOnlyTheCode() {
        Report report = Report.parse(Contract.read("rejected.json"));

        assertEquals(Report.Status.REJECTED, report.status);
        assertEquals("PROTO_FORMAT", report.code);
        assertTrue(report.lines.isEmpty());
        assertEquals("", report.receiptId);
    }

    @Test
    void unwritableProjectionIsAnInternalRejection() {
        Report report = Report.parse(Contract.read("rejected-internal.json"));

        assertEquals(Report.Status.REJECTED, report.status);
        assertEquals(Report.INTERNAL, report.code);
    }

    @ParameterizedTest
    @ValueSource(strings = {"grant", "request"})
    void fileThatIsNotAnInitialDeliveryKeepsItsKind(String kind) {
        Report report = Report.parse(Contract.read("unsupported-" + kind + ".json"));

        assertEquals(Report.Status.UNSUPPORTED, report.status);
        assertEquals(kind, report.kind);
    }

    @ParameterizedTest
    @ValueSource(
            strings = {
                "",
                "no es JSON",
                "[]",
                "{}",
                "{\"status\":\"otro\"}",
                "{\"status\":\"verified\"}",
                "{\"status\":\"verified\",\"receiptId\":\"\",\"lines\":[]}",
                "{\"status\":\"rejected\"}"
            })
    void whatIsNotUnderstoodIsNeverAVerifiedDelivery(String json) {
        Report report = Report.parse(json);

        assertEquals(Report.Status.REJECTED, report.status);
        assertEquals(Report.INTERNAL, report.code);
    }

    @Test
    void malformedPositionsAreSkipped() {
        Report report =
                Report.parse(
                        "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[7,{\"position\":2}]}");

        assertEquals(1, report.lines.size());
        assertEquals(2, report.lines.get(0).position);
    }

    @Test
    void positionsCannotBeChangedAfterReading() {
        Report report = Report.parse(Contract.read("verified.json"));

        assertThrows(UnsupportedOperationException.class, () -> report.lines.remove(0));
    }
}
