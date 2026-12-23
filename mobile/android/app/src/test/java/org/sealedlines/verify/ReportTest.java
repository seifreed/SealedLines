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
                "{\"status\":7}",
                "{\"status\":\"rejected\"}",
                "{\"status\":\"rejected\",\"code\":7}",
                "{\"status\":\"rejected\",\"code\":\"\"}",
                "{\"status\":\"rejected\",\"code\":\"PROTO_FORMAT\",\"otro\":1}",
                "{\"status\":\"unsupported\"}",
                "{\"status\":\"unsupported\",\"kind\":7}",
                "{\"status\":\"unsupported\",\"kind\":\"grant\",\"otro\":1}"
            })
    void whatIsNotUnderstoodIsARejectionOfItsOwn(String json) {
        Report report = Report.parse(json);

        assertEquals(Report.Status.REJECTED, report.status);
        assertEquals(Report.UNREADABLE, report.code);
    }

    @Test
    void missingAnswerIsARejection() {
        assertEquals(Report.UNREADABLE, Report.parse(null).code);
        assertEquals(Report.UNREADABLE, Report.from(null).code);
    }

    /** Un informe «verified» con esas posiciones en `lines`. */
    private static String verified(String lines) {
        return "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":" + lines + "}";
    }

    /**
     * Hallazgo 22 de la cuarta auditoría: un informe que no se entiende entero
     * no es una entrega comprobada, aunque diga «verified».
     */
    @ParameterizedTest
    @ValueSource(
            strings = {
                // Posición que no es un objeto, junto a otra válida.
                "[7,{\"position\":2}]",
                "[{\"position\":1},null]",
                "[{\"position\":1},\"2\"]",
                // Posición sin número, con otro tipo o fuera de su sitio.
                "[{}]",
                "[{\"alias\":\"A\",\"text\":\"hola\"}]",
                "[{\"position\":\"1\"}]",
                "[{\"position\":1.5}]",
                "[{\"position\":null}]",
                "[{\"position\":0}]",
                "[{\"position\":2}]",
                "[{\"position\":1},{\"position\":1}]",
                "[{\"position\":1},{\"position\":3}]",
                "[{\"position\":2},{\"position\":1}]",
                // Mensaje a medias o con otro tipo.
                "[{\"position\":1,\"text\":\"hola\"}]",
                "[{\"position\":1,\"alias\":\"A\"}]",
                "[{\"position\":1,\"alias\":\"A\",\"text\":7}]",
                "[{\"position\":1,\"alias\":7,\"text\":\"hola\"}]",
                "[{\"position\":1,\"alias\":\"A\",\"text\":null}]",
                // Campo que esta aplicación no conoce.
                "[{\"position\":1,\"nota\":\"x\"}]",
                // Sin posiciones.
                "[]",
                "{}",
                "7",
                "null"
            })
    void verifiedReportWithAnUnreadablePositionIsRejected(String lines) {
        Report report = Report.parse(verified(lines));

        assertEquals(Report.Status.REJECTED, report.status);
        assertEquals(Report.UNREADABLE, report.code);
        assertTrue(report.lines.isEmpty());
        assertEquals("", report.receiptId);
    }

    @ParameterizedTest
    @ValueSource(
            strings = {
                "{\"status\":\"verified\"}",
                "{\"status\":\"verified\",\"receiptId\":\"r\"}",
                "{\"status\":\"verified\",\"lines\":[{\"position\":1}]}",
                "{\"status\":\"verified\",\"receiptId\":\"\",\"lines\":[{\"position\":1}]}",
                "{\"status\":\"verified\",\"receiptId\":7,\"lines\":[{\"position\":1}]}",
                "{\"status\":\"verified\",\"receiptId\":\"r\",\"lines\":[{\"position\":1}],"
                        + "\"aviso\":\"x\"}"
            })
    void verifiedReportWithoutItsReferenceOrItsPositionsIsRejected(String json) {
        Report report = Report.parse(json);

        assertEquals(Report.Status.REJECTED, report.status);
        assertEquals(Report.UNREADABLE, report.code);
    }

    @Test
    void verifiedReportReadInFullIsStillVerified() {
        Report report =
                Report.parse(verified("[{\"position\":1,\"alias\":\"A\",\"text\":\"\"}]"));

        assertEquals(Report.Status.VERIFIED, report.status);
        assertEquals("", report.lines.get(0).text);
        assertTrue(report.lines.get(0).revealed());
    }

    @Test
    void positionsCannotBeChangedAfterReading() {
        Report report = Report.parse(Contract.read("verified.json"));

        assertThrows(UnsupportedOperationException.class, () -> report.lines.remove(0));
    }
}
