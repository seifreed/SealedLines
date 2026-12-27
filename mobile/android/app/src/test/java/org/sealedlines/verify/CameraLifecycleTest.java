package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class CameraLifecycleTest {
    /** Dispositivo de pega que cuenta cuántas veces se cierra. */
    private static final class Device implements CameraLifecycle.Device {
        int closes;

        @Override
        public void close() {
            closes++;
        }
    }

    private final CameraLifecycle lifecycle = new CameraLifecycle();
    private final Device device = new Device();

    @Test
    void readingKeepsTheDeviceOpenUntilItEnds() {
        assertTrue(lifecycle.begin());
        assertTrue(lifecycle.opened(device));
        assertTrue(lifecycle.open());
        assertEquals(0, device.closes);

        lifecycle.end();

        assertFalse(lifecycle.open());
        assertEquals(1, device.closes);
    }

    /** Hallazgo 22: cancelar entre la petición de apertura y su llegada. */
    @Test
    void deviceThatArrivesAfterTheReadingEndedIsClosedOnArrival() {
        lifecycle.begin();
        lifecycle.end();

        assertFalse(lifecycle.opened(device));

        assertFalse(lifecycle.open());
        assertEquals(1, device.closes);
    }

    @Test
    void endingTwiceClosesTheDeviceOnce() {
        lifecycle.begin();
        lifecycle.opened(device);

        lifecycle.end();
        lifecycle.end();

        assertEquals(1, device.closes);
    }

    @Test
    void readingThatEndedBeforeStartingNeverAsksForTheCamera() {
        lifecycle.end();

        assertFalse(lifecycle.begin());
    }

    @Test
    void cameraIsRequestedOnlyOncePerReading() {
        assertTrue(lifecycle.begin());

        assertFalse(lifecycle.begin());
    }

    @Test
    void secondDeviceForTheSameReadingIsClosed() {
        Device second = new Device();
        lifecycle.begin();
        lifecycle.opened(device);

        assertFalse(lifecycle.opened(second));

        assertEquals(1, second.closes);
        assertEquals(0, device.closes);
        assertTrue(lifecycle.open());
    }

    /** Hallazgo M5: el fallo de una lectura en curso se avisa, y el dispositivo se cierra. */
    @Test
    void failureOfAnOpenReadingIsReportedOnceAndClosesTheDevice() {
        lifecycle.begin();
        lifecycle.opened(device);

        assertTrue(lifecycle.fail());
        assertFalse(lifecycle.fail());

        assertFalse(lifecycle.open());
        assertEquals(1, device.closes);
    }

    /**
     * La lectura ya ha terminado cuando se cierra el dispositivo: uno que
     * avisa de un fallo mientras se cierra no provoca un segundo aviso ni un
     * segundo cierre.
     */
    @Test
    void deviceThatFailsWhileItIsBeingClosedFindsTheReadingAlreadyEnded() {
        boolean[] reported = new boolean[1];
        int[] closes = new int[1];
        lifecycle.begin();
        lifecycle.opened(
                () -> {
                    closes[0]++;
                    reported[0] = lifecycle.fail();
                });

        lifecycle.end();

        assertFalse(reported[0]);
        assertEquals(1, closes[0]);
    }

    @Test
    void failureWhileTheCameraIsStillOpeningIsReportedAndTheLateDeviceIsClosed() {
        lifecycle.begin();

        assertTrue(lifecycle.fail());

        assertFalse(lifecycle.opened(device));
        assertEquals(1, device.closes);
        assertFalse(lifecycle.fail());
    }

    @Test
    void failureOfAReadingThatAlreadyEndedIsNotReported() {
        lifecycle.begin();
        lifecycle.opened(device);
        lifecycle.end();

        assertFalse(lifecycle.fail());

        assertEquals(1, device.closes);
    }

    @Test
    void failureBeforeTheReadingStartsIsNotReportedAndEndsIt() {
        assertFalse(lifecycle.fail());

        assertFalse(lifecycle.begin());
    }
}
