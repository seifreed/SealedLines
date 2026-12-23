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
}
