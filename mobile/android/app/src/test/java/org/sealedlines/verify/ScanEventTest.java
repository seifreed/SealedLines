package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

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

    /** La que no se entiende no deja la lectura esperando para siempre. */
    @ParameterizedTest
    @ValueSource(
            strings = {
                "",
                "no es JSON",
                "{}",
                "{\"status\":\"otro\"}",
                "{\"status\":\"idle\",\"otro\":1}",
                "{\"status\":\"complete\"}",
                "{\"status\":\"complete\",\"report\":7}",
                "{\"status\":\"partial\"}",
                "{\"status\":\"partial\",\"received\":\"1\",\"total\":8}",
                "{\"status\":\"partial\",\"received\":9,\"total\":8}",
                "{\"status\":\"partial\",\"received\":-1,\"total\":8}",
                "{\"status\":\"notice\"}",
                "{\"status\":\"notice\",\"code\":7}"
            })
    void whatIsNotUnderstoodEndsTheReadingWithARejection(String json) {
        ScanEvent event = ScanEvent.parse(json);

        assertEquals(ScanEvent.Status.COMPLETE, event.status);
        assertEquals(Report.Status.REJECTED, event.report.status);
        assertEquals(Report.UNREADABLE, event.report.code);
    }

    @Test
    void missingAnswerEndsTheReadingWithARejection() {
        assertEquals(Report.UNREADABLE, ScanEvent.parse(null).report.code);
    }

    @Test
    void completeTransferWithAnUnreadableVerdictIsRejected() {
        ScanEvent event =
                ScanEvent.parse(
                        "{\"status\":\"complete\",\"report\":{\"status\":\"verified\","
                                + "\"receiptId\":\"r\",\"lines\":[{\"position\":2}]}}");

        assertEquals(ScanEvent.Status.COMPLETE, event.status);
        assertEquals(Report.Status.REJECTED, event.report.status);
        assertEquals(Report.UNREADABLE, event.report.code);
    }

    @Test
    void sameProgressIsRecognised() {
        ScanEvent first = ScanEvent.parse(Contract.read("scan-partial.json"));
        ScanEvent again = ScanEvent.parse(Contract.read("scan-partial.json"));
        ScanEvent later = ScanEvent.parse("{\"status\":\"partial\",\"received\":2,\"total\":8}");
        ScanEvent notice = ScanEvent.parse(Contract.read("scan-notice.json"));

        assertTrue(first.sameProgress(again));
        assertFalse(first.sameProgress(later));
        assertFalse(first.sameProgress(notice));
        assertFalse(first.sameProgress(ScanEvent.WAITING));
    }
}
