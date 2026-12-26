package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

/** Hallazgo 24 de la cuarta auditoría: el sensor no siempre está a 90 grados. */
class PreviewGeometryTest {
    /** Sensor, giro de la pantalla, giro de la imagen con la cámara trasera. */
    @ParameterizedTest
    @CsvSource({
        "90, 0, 90", "90, 90, 0", "90, 180, 270", "90, 270, 180",
        "270, 0, 270", "270, 90, 180", "270, 180, 90", "270, 270, 0",
        "0, 0, 0", "0, 90, 270", "0, 180, 180", "0, 270, 90",
        "180, 0, 180", "180, 90, 90", "180, 180, 0", "180, 270, 270"
    })
    void backCameraImageTurnsAgainstTheDisplay(int sensor, int display, int expected) {
        assertEquals(expected, PreviewGeometry.rotation(sensor, display, false));
    }

    /** Sensor, giro de la pantalla, giro de la imagen con la cámara delantera. */
    @ParameterizedTest
    @CsvSource({
        "270, 0, 270", "270, 90, 0", "270, 180, 90", "270, 270, 180",
        "90, 0, 90", "90, 90, 180", "90, 180, 270", "90, 270, 0"
    })
    void frontCameraImageTurnsWithTheDisplay(int sensor, int display, int expected) {
        assertEquals(expected, PreviewGeometry.rotation(sensor, display, true));
    }

    @Test
    void quarterTurnsSwapTheSidesOfTheImage() {
        assertFalse(PreviewGeometry.swapsSides(0));
        assertTrue(PreviewGeometry.swapsSides(90));
        assertFalse(PreviewGeometry.swapsSides(180));
        assertTrue(PreviewGeometry.swapsSides(270));
    }

    @Test
    void phoneHeldUprightShowsTheImageTallerThanWide() {
        // Sensor a 90 grados, pantalla sin girar: 1280×720 se ve 720×1280.
        int[] fitted = PreviewGeometry.fit(1080, 1600, 1280, 720, 90);

        assertArrayEquals(new int[] {900, 1600}, fitted);
    }

    @Test
    void phoneOnItsSideShowsTheImageWiderThanTall() {
        int[] fitted = PreviewGeometry.fit(2000, 900, 1280, 720, 0);

        assertArrayEquals(new int[] {1600, 900}, fitted);
    }

    /** El caso que la aplicación suponía mal: tableta con el sensor sin girar. */
    @Test
    void sensorMountedUprightIsNotTurnedOnAnUprightDisplay() {
        int[] fitted = PreviewGeometry.fit(1600, 2000, 1280, 720, PreviewGeometry.rotation(0, 0, false));

        assertArrayEquals(new int[] {1600, 900}, fitted);
    }

    @Test
    void sensorMountedUprightIsTurnedWhenTheDisplayTurns() {
        int[] fitted =
                PreviewGeometry.fit(2000, 1600, 1280, 720, PreviewGeometry.rotation(0, 90, false));

        assertArrayEquals(new int[] {900, 1600}, fitted);
    }

    @Test
    void narrowGapIsFilledAcrossAndTallGapUpAndDown() {
        assertArrayEquals(new int[] {720, 1280}, PreviewGeometry.fit(720, 5000, 1280, 720, 90));
        assertArrayEquals(new int[] {720, 1280}, PreviewGeometry.fit(5000, 1280, 1280, 720, 90));
    }

    @Test
    void fittedImageNeverLeavesItsGap() {
        for (int rotation = 0; rotation < 360; rotation += 90) {
            int[] fitted = PreviewGeometry.fit(1081, 1733, 1920, 1080, rotation);

            assertTrue(fitted[0] <= 1081 && fitted[1] <= 1733, "giro " + rotation);
            assertTrue(fitted[0] == 1081 || fitted[1] == 1733, "giro " + rotation);
        }
    }

    /** Auditoría 14: cada medida que falta, sola, basta para no ocupar nada. */
    @ParameterizedTest
    @CsvSource({
        "0, 1600, 1280, 720",
        "1080, 0, 1280, 720",
        "1080, 1600, 0, 720",
        "1080, 1600, 1280, 0",
        "-1, 1600, 1280, 720",
        "1080, -1, 1280, 720",
        "1080, 1600, -1, 720",
        "1080, 1600, 1280, -1",
        "-1080, -1600, 1280, 720",
        "1080, 1600, -1280, -720"
    })
    void anySizeThatIsMissingTakesNoRoom(int width, int height, int imageWidth, int imageHeight) {
        for (int rotation : new int[] {0, 90}) {
            assertArrayEquals(
                    new int[] {0, 0},
                    PreviewGeometry.fit(width, height, imageWidth, imageHeight, rotation));
        }
    }

    /** La medida más pequeña que existe ya se ajusta. */
    @Test
    void smallestSizesAreFitted() {
        assertArrayEquals(new int[] {1, 1}, PreviewGeometry.fit(1, 1, 1, 1, 0));
        assertArrayEquals(new int[] {1, 1}, PreviewGeometry.fit(1, 5, 1, 1, 90));
        assertArrayEquals(new int[] {1, 1}, PreviewGeometry.fit(5, 1, 1, 1, 0));
        assertArrayEquals(new int[] {5, 5}, PreviewGeometry.fit(5, 5, 1, 1, 0));
    }

    @Test
    void gapWithoutSizeTakesNoRoom() {
        assertArrayEquals(new int[] {0, 0}, PreviewGeometry.fit(0, 0, 1280, 720, 90));
        assertArrayEquals(new int[] {0, 0}, PreviewGeometry.fit(1080, 0, 1280, 720, 90));
        assertArrayEquals(new int[] {0, 0}, PreviewGeometry.fit(1080, 1600, 0, 0, 90));
    }

    @Test
    void hugeSizesDoNotOverflow() {
        int[] fitted = PreviewGeometry.fit(100_000, 100_000, 60_000, 40_000, 0);

        assertArrayEquals(new int[] {100_000, 66_666}, fitted);
    }
}
