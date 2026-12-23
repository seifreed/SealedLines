package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class ScanEventTest {
    @Test
    void imageWithoutCodesIsIdle() {
        assertEquals(ScanEvent.Status.IDLE, ScanEvent.parse(Contract.read("scan-idle.json")).status);
    }

    @Test
    void progressCountsFrames() {
        ScanEvent event = ScanEvent.parse(Contract.read("scan-partial.json"));

        assertEquals(ScanEvent.Status.PARTIAL, event.status);
        assertEquals(1, event.received);
        assertEquals(8, event.total);
    }

    @Test
    void noticeCarriesOnlyTheCode() {
        ScanEvent event = ScanEvent.parse(Contract.read("scan-notice.json"));

        assertEquals(ScanEvent.Status.NOTICE, event.status);
        assertEquals("QR_IMAGE", event.code);
        assertNull(event.report);
    }

    @Test
    void completeTransferBringsItsVerdict() {
        ScanEvent event = ScanEvent.parse(Contract.read("scan-complete.json"));

        assertEquals(ScanEvent.Status.COMPLETE, event.status);
        assertEquals(Report.Status.VERIFIED, event.report.status);
        assertEquals(3, event.report.lines.size());
    }

    @Test
    void completeTransferWithoutVerdictIsRejected() {
        ScanEvent event = ScanEvent.parse("{\"status\":\"complete\"}");

        assertEquals(ScanEvent.Status.COMPLETE, event.status);
        assertEquals(Report.Status.REJECTED, event.report.status);
        assertEquals(Report.INTERNAL, event.report.code);
    }

    @ParameterizedTest
    @ValueSource(strings = {"", "no es JSON", "{}", "{\"status\":\"otro\"}"})
    void whatIsNotUnderstoodKeepsTheReadingWaiting(String json) {
        assertEquals(ScanEvent.Status.IDLE, ScanEvent.parse(json).status);
    }
}
