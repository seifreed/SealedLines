package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;
import org.junit.jupiter.params.provider.ValueSource;

class ScanEventTest {
    @Test
    void imageWithoutCodesIsIdle() {
        ScanEvent event = ScanEvent.parse(Contract.read("scan-idle.json"));

        assertSame(ScanEvent.WAITING, event);
        assertEquals(ScanEvent.Status.IDLE, event.status);
        assertEquals(0, event.received);
        assertEquals(0, event.total);
        assertEquals("", event.code);
        assertNull(event.report);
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
        assertEquals(0, event.received);
        assertEquals(0, event.total);
    }

    @Test
    void completeTransferBringsItsVerdict() {
        ScanEvent event = ScanEvent.parse(Contract.read("scan-complete.json"));

        assertEquals(ScanEvent.Status.COMPLETE, event.status);
        assertEquals(Report.Status.VERIFIED, event.report.status);
        assertEquals(3, event.report.lines.size());
        assertEquals(0, event.received);
        assertEquals(0, event.total);
        assertEquals("", event.code);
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
                "{\"status\":\"partial\",\"received\":0,\"total\":0}",
                "{\"status\":\"partial\",\"received\":-1,\"total\":-1}",
                "{\"status\":\"partial\",\"received\":1}",
                "{\"status\":\"partial\",\"total\":8}",
                "{\"status\":\"partial\",\"received\":1,\"total\":8,\"otro\":1}",
                "{\"status\":\"notice\",\"code\":\"\"}",
                "{\"status\":\"notice\",\"code\":\"QR_IMAGE\",\"otro\":1}",
                "{\"status\":\"complete\",\"report\":{\"status\":\"rejected\","
                        + "\"code\":\"PROTO_FORMAT\"},\"otro\":1}",
                "{\"status\":\"notice\"}",
                "{\"status\":\"notice\",\"code\":7}"
            })
    void whatIsNotUnderstoodEndsTheReadingWithARejection(String json) {
        ScanEvent event = ScanEvent.parse(json);

        assertEquals(ScanEvent.Status.COMPLETE, event.status);
        assertEquals(Report.Status.REJECTED, event.report.status);
        assertEquals(Report.UNREADABLE, event.report.code);
    }

    /** Menor 8 de la auditoría 14: los bordes del progreso que sí es de un envío. */
    @ParameterizedTest
    @CsvSource({"0, 1", "1, 1", "0, 8", "8, 8"})
    void progressOfATransferWithFramesIsRead(int received, int total) {
        ScanEvent event =
                ScanEvent.parse(
                        "{\"status\":\"partial\",\"received\":"
                                + received
                                + ",\"total\":"
                                + total
                                + "}");

        assertEquals(ScanEvent.Status.PARTIAL, event.status);
        assertEquals(received, event.received);
        assertEquals(total, event.total);
        assertEquals("", event.code);
        assertNull(event.report);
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

    /** Otro envío con las mismas tramas leídas, u otro aviso, es otra cosa que pintar. */
    @Test
    void progressOfAnotherTransferAndAnotherNoticeAreNotTheSame() {
        ScanEvent first = ScanEvent.parse(Contract.read("scan-partial.json"));
        ScanEvent longer = ScanEvent.parse("{\"status\":\"partial\",\"received\":1,\"total\":9}");
        ScanEvent notice = ScanEvent.parse(Contract.read("scan-notice.json"));
        ScanEvent other = ScanEvent.parse("{\"status\":\"notice\",\"code\":\"QR_FRAME\"}");

        assertFalse(first.sameProgress(longer));
        assertFalse(notice.sameProgress(other));
        assertTrue(notice.sameProgress(ScanEvent.parse(Contract.read("scan-notice.json"))));
    }
}
