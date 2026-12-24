package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/** La cámara solo está encendida con la lectura delante, y cada lectura tiene la suya. */
class CameraGateTest {
    private static final Report VERDICT = Report.rejected("PROTO_FORMAT");

    private final CameraGate gate = new CameraGate();

    @Test
    void readingInTheForegroundTurnsTheCameraOnOnce() {
        ViewState reading = ViewState.scan(1);

        assertFalse(gate.release(reading, true));
        assertTrue(gate.acquire(reading, true));
        assertFalse(gate.release(reading, true));
        assertFalse(gate.acquire(reading, true));
    }

    @Test
    void progressOfTheSameReadingKeepsItsCamera() {
        ViewState reading = ViewState.scan(1);
        gate.acquire(reading, true);
        ViewState progress = reading.scanning(ScanEvent.parse(Contract.read("scan-partial.json")));

        assertFalse(gate.release(progress, true));
        assertFalse(gate.acquire(progress, true));
    }

    @Test
    void homeAndVerdictNeverTurnTheCameraOn() {
        assertFalse(gate.acquire(ViewState.home(1, ViewState.Notice.NONE), true));
        assertFalse(gate.acquire(ViewState.scan(1).result(VERDICT), true));
    }

    @Test
    void readingInTheBackgroundDoesNotTurnTheCameraOn() {
        assertFalse(gate.acquire(ViewState.scan(1), false));
    }

    @Test
    void leavingTheForegroundReleasesTheCameraOnce() {
        ViewState reading = ViewState.scan(1);
        gate.acquire(reading, true);

        assertTrue(gate.release(reading, false));
        assertFalse(gate.release(reading, false));
        assertFalse(gate.acquire(reading, false));
    }

    @Test
    void comingBackToTheSameReadingTurnsTheCameraOnAgain() {
        ViewState reading = ViewState.scan(1);
        gate.acquire(reading, true);
        gate.release(reading, false);

        assertTrue(gate.acquire(reading, true));
    }

    @Test
    void verdictReleasesTheCamera() {
        ViewState reading = ViewState.scan(1);
        gate.acquire(reading, true);

        assertTrue(gate.release(reading.result(VERDICT), true));
    }

    @Test
    void cancellingReleasesTheCamera() {
        gate.acquire(ViewState.scan(1), true);

        assertTrue(gate.release(ViewState.home(2, ViewState.Notice.NONE), true));
    }

    @Test
    void anotherReadingGetsACameraOfItsOwn() {
        gate.acquire(ViewState.scan(1), true);
        ViewState another = ViewState.scan(2);

        assertTrue(gate.release(another, true));
        assertTrue(gate.acquire(another, true));
    }
}
