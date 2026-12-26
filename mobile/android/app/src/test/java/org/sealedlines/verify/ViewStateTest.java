package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/**
 * Menor 4 de la auditoría 14: cada transición solo existe desde el estado que
 * la admite, así que no se puede construir un veredicto sin informe, un
 * progreso sin lectura ni una referencia sin entrega comprobada.
 */
class ViewStateTest {
    private static final Report VERIFIED = Report.parse(Contract.read("verified.json"));
    private static final Report REJECTED = Report.parse(Contract.read("rejected.json"));
    private static final ScanEvent PROGRESS = ScanEvent.parse(Contract.read("scan-partial.json"));
    private static final Comparison MATCHED =
            Comparison.parse(Contract.read("compared-matched.json"));

    private final ViewState home = ViewState.home(7, ViewState.Notice.WORKING);
    private final ViewState reading = ViewState.scan(7);

    @Test
    void homeKeepsItsRequestAndItsNoticeAndNothingElse() {
        assertEquals(7, home.ticket);
        assertSame(ViewState.Screen.HOME, home.screen);
        assertSame(ViewState.Notice.WORKING, home.notice);
        assertSame(ScanEvent.WAITING, home.progress);
        assertNull(home.report);
        assertEquals("", home.reference);
        assertSame(Comparison.NONE, home.comparison);
        assertFalse(home.verified());
    }

    @Test
    void readingStartsWaitingAndKeepsItsRequestThroughItsProgress() {
        ViewState progress = reading.scanning(PROGRESS);

        assertSame(ViewState.Screen.SCAN, reading.screen);
        assertSame(ScanEvent.WAITING, reading.progress);
        assertSame(ViewState.Notice.NONE, reading.notice);
        assertEquals(7, reading.ticket);
        assertSame(ViewState.Screen.SCAN, progress.screen);
        assertSame(PROGRESS, progress.progress);
        assertEquals(7, progress.ticket);
        assertNull(progress.report);
        assertFalse(progress.verified());
        assertEquals("", reading.reference);
        assertEquals("", progress.reference);
        assertSame(Comparison.NONE, reading.comparison);
        assertSame(Comparison.NONE, progress.comparison);
        assertNull(reading.report);
    }

    @Test
    void verdictKeepsItsRequestAndForgetsTheProgressOfItsReading() {
        ViewState verdict = reading.scanning(PROGRESS).result(VERIFIED);

        assertSame(ViewState.Screen.RESULT, verdict.screen);
        assertSame(VERIFIED, verdict.report);
        assertEquals(7, verdict.ticket);
        assertSame(ScanEvent.WAITING, verdict.progress);
        assertSame(ViewState.Notice.NONE, verdict.notice);
        assertEquals("", verdict.reference);
        assertSame(Comparison.NONE, verdict.comparison);
        assertTrue(verdict.verified());
    }

    @Test
    void onlyACheckedDeliveryIsVerified() {
        assertTrue(home.result(VERIFIED).verified());
        assertFalse(home.result(REJECTED).verified());
        assertFalse(home.result(Report.parse(Contract.read("unsupported-grant.json"))).verified());
    }

    @Test
    void writtenReferenceStaysWithItsVerdictAndLosesAnEarlierComparison() {
        ViewState compared = home.result(VERIFIED).typed("una").compared(MATCHED);

        assertEquals("una", compared.reference);
        assertSame(MATCHED, compared.comparison);
        assertSame(VERIFIED, compared.report);
        assertEquals(7, compared.ticket);
        assertTrue(compared.verified());

        ViewState corrected = compared.typed("otra");

        assertEquals("otra", corrected.reference);
        assertSame(Comparison.NONE, corrected.comparison);
        assertSame(VERIFIED, corrected.report);
        assertEquals(7, corrected.ticket);
        assertTrue(corrected.verified());
    }

    @Test
    void progressOnlyExistsDuringAReading() {
        assertThrows(IllegalStateException.class, () -> home.scanning(PROGRESS));
        assertThrows(
                IllegalStateException.class, () -> home.result(VERIFIED).scanning(PROGRESS));
    }

    @Test
    void verdictWithoutAReportCannotBeBuilt() {
        assertThrows(IllegalStateException.class, () -> home.result(null));
        assertThrows(IllegalStateException.class, () -> reading.result(null));
    }

    @Test
    void referenceAndComparisonOnlyExistNextToACheckedDelivery() {
        for (ViewState state : new ViewState[] {home, reading, home.result(REJECTED)}) {
            assertThrows(IllegalStateException.class, () -> state.typed("una"));
            assertThrows(IllegalStateException.class, () -> state.compared(MATCHED));
        }
    }
}
