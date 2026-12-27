package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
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
        assertEquals("", report.code);
        assertEquals("", report.kind);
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
        assertEquals("B", painted(line.alias));
        assertEquals("Si haces eso, no vuelvas mañana.", painted(line.text));
        assertEquals(1, line.text.size());
        assertFalse(line.text.get(0).marked());
    }

    /** Lo que llega a la vista: los trozos seguidos, con cada código escrito. */
    private static String painted(List<Segment> segments) {
        return Shown.of(segments, code -> code).text;
    }

    /**
     * Hallazgo 1 de la séptima auditoría: un carácter que cambia el orden de
     * lectura o que no se ve llega como su código y se pinta como su código.
     */
    @Test
    void markedCharactersArriveAndArePaintedAsTheirCodes() {
        Report report = Report.parse(Contract.read("verified-marked.json"));
        Report.Line line = report.lines.get(1);

        assertEquals(Report.Status.VERIFIED, report.status);
        assertEquals(2, line.alias.size());
        assertEquals("B", line.alias.get(0).text);
        assertEquals("U+200B", line.alias.get(1).code);
        assertEquals(3, line.text.size());
        assertEquals("abc", line.text.get(0).text);
        assertTrue(line.text.get(1).marked());
        assertEquals("U+202E", line.text.get(1).code);
        assertNull(line.text.get(1).text);
        assertEquals("dcba", line.text.get(2).text);
        assertEquals("BU+200B", painted(line.alias));
        assertEquals("abcU+202Edcba", painted(line.text));
    }

    @Test
    void segmentsCannotBeChangedAfterReading() {
        Report.Line line = Report.parse(Contract.read("verified-marked.json")).lines.get(1);

        assertThrows(UnsupportedOperationException.class, () -> line.text.remove(0));
        assertThrows(UnsupportedOperationException.class, () -> line.alias.remove(0));
    }

    @Test
    void rejectionCarriesOnlyTheCode() {
        Report report = Report.parse(Contract.read("rejected.json"));

        assertEquals(Report.Status.REJECTED, report.status);
        assertEquals("PROTO_FORMAT", report.code);
        assertTrue(report.lines.isEmpty());
        assertEquals("", report.receiptId);
        assertEquals("", report.kind);
        assertEquals(0, report.revealed());
        assertEquals(0, report.hidden());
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
        assertEquals("", report.receiptId);
        assertEquals("", report.code);
        assertTrue(report.lines.isEmpty());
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
                "{\"status\":\"unsupported\",\"kind\":\"\"}",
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
                "[{\"position\":1,\"text\":[{\"text\":\"hola\"}]}]",
                "[{\"position\":1,\"alias\":[{\"text\":\"A\"}]}]",
                "[{\"position\":1,\"alias\":[{\"text\":\"A\"}],\"text\":7}]",
                "[{\"position\":1,\"alias\":7,\"text\":[{\"text\":\"hola\"}]}]",
                "[{\"position\":1,\"alias\":[{\"text\":\"A\"}],\"text\":null}]",
                // Alias o texto como cadena, que es el contrato anterior.
                "[{\"position\":1,\"alias\":\"A\",\"text\":\"hola\"}]",
                "[{\"position\":1,\"alias\":[{\"text\":\"A\"}],\"text\":\"hola\"}]",
                "[{\"position\":1,\"alias\":\"A\",\"text\":[{\"text\":\"hola\"}]}]",
                "[{\"position\":1,\"alias\":{\"text\":\"A\"},\"text\":[]}]",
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

    /** Un informe «verified» con una posición revelada cuyo texto son esos trozos. */
    private static String revealed(String segments) {
        return verified(
                "[{\"position\":1,\"alias\":[{\"text\":\"A\"}],\"text\":" + segments + "}]");
    }

    @Test
    void verifiedReportReadInFullIsStillVerified() {
        Report report = Report.parse(revealed("[]"));

        assertEquals(Report.Status.VERIFIED, report.status);
        assertTrue(report.lines.get(0).text.isEmpty());
        assertEquals("", painted(report.lines.get(0).text));
        assertTrue(report.lines.get(0).revealed());
    }

    /** Un trozo trae exactamente una clave, con su tipo y su forma. */
    @ParameterizedTest
    @ValueSource(
            strings = {
                // Trozo que no es un objeto.
                "[7]",
                "[\"hola\"]",
                "[null]",
                "[[]]",
                "[{\"text\":\"a\"},7]",
                // Ninguna clave, las dos o una que no se conoce.
                "[{}]",
                "[{\"text\":\"a\",\"code\":\"U+202E\"}]",
                "[{\"nota\":\"x\"}]",
                "[{\"text\":\"a\",\"nota\":\"x\"}]",
                "[{\"code\":\"U+202E\",\"nota\":\"x\"}]",
                // Otro tipo.
                "[{\"text\":7}]",
                "[{\"text\":null}]",
                "[{\"text\":[\"a\"]}]",
                "[{\"code\":7}]",
                "[{\"code\":null}]",
                "[{\"code\":8238}]",
                // Trozo de texto vacío: el núcleo no lo escribe.
                "[{\"text\":\"\"}]",
                // Código que no es «U+» y de cuatro a seis hexadecimales en mayúsculas.
                "[{\"code\":\"\"}]",
                "[{\"code\":\"U+\"}]",
                "[{\"code\":\"U+202\"}]",
                "[{\"code\":\"U+202e\"}]",
                "[{\"code\":\"u+202E\"}]",
                "[{\"code\":\"202E\"}]",
                "[{\"code\":\"U+1234567\"}]",
                "[{\"code\":\"U+202G\"}]",
                "[{\"code\":\" U+202E\"}]",
                "[{\"code\":\"U+202E \"}]",
                "[{\"code\":\"U+202E\\n\"}]",
                "[{\"code\":\"U+202EU+202E\"}]",
                // El carácter en lugar de su código.
                "[{\"code\":\"\\u202e\"}]",
                "[{\"text\":\"abc\\u202edcba\"}]",
                "[{\"text\":\"pa\\u200bgo\"}]"
            })
    void revealedTextWithAnUnreadableSegmentIsRejected(String segments) {
        for (String json : new String[] {revealed(segments), aliased(segments)}) {
            Report report = Report.parse(json);

            assertEquals(Report.Status.REJECTED, report.status, json);
            assertEquals(Report.UNREADABLE, report.code, json);
            assertTrue(report.lines.isEmpty(), json);
        }
    }

    /** Lo mismo que {@link #revealed}, con los trozos en el alias. */
    private static String aliased(String segments) {
        return verified("[{\"position\":1,\"alias\":" + segments + ",\"text\":[]}]");
    }

    @ParameterizedTest
    @ValueSource(strings = {"U+0000", "U+202E", "U+E0001", "U+10FFFF"})
    void codeOfFourToSixDigitsIsRead(String code) {
        Report report = Report.parse(revealed("[{\"code\":\"" + code + "\"}]"));

        assertEquals(Report.Status.VERIFIED, report.status);
        assertEquals(code, report.lines.get(0).text.get(0).code);
    }

    @Test
    void positionsCannotBeChangedAfterReading() {
        Report report = Report.parse(Contract.read("verified.json"));

        assertThrows(UnsupportedOperationException.class, () -> report.lines.remove(0));
    }
}
