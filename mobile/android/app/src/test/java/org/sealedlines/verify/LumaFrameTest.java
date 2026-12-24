package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

class LumaFrameTest {
    /** Imagen de pega: cada píxel vale `first` más su lugar. Cuenta las filas que se le piden. */
    private static final class Picture implements LumaFrame.Source {
        private final int width;
        private final int height;
        private final int first;
        int rowsRead;

        Picture(int width, int height, int first) {
            this.width = width;
            this.height = height;
            this.first = first;
        }

        @Override
        public int width() {
            return width;
        }

        @Override
        public int height() {
            return height;
        }

        @Override
        public void row(int row, byte[] into, int offset) {
            rowsRead++;
            for (int column = 0; column < width; column++) {
                into[offset + column] = (byte) (first + row * width + column);
            }
        }
    }

    private final LumaFrame frame = new LumaFrame(3, 2);

    @Test
    void imageOfTheRequestedSizeIsCopiedRowByRow() {
        Picture picture = new Picture(3, 2, 10);

        assertTrue(frame.take(picture));

        assertEquals(2, picture.rowsRead);
        assertArrayEquals(new byte[] {10, 11, 12, 13, 14, 15}, frame.luma());
    }

    /** Hallazgo M5: la cámara entrega otro tamaño que el pedido. */
    @ParameterizedTest
    @CsvSource({"4, 2", "3, 3", "2, 2", "3, 1", "1, 1", "0, 0", "640, 480", "2, 3", "6, 1", "1, 6"})
    void imageOfAnotherSizeIsRefusedAndNothingIsCopied(int width, int height) {
        frame.take(new Picture(3, 2, 10));
        Picture other = new Picture(width, height, 100);

        assertFalse(frame.take(other));

        assertEquals(0, other.rowsRead);
        assertArrayEquals(new byte[] {10, 11, 12, 13, 14, 15}, frame.luma());
    }

    @Test
    void nextImageReplacesThePreviousOneInTheSameBuffer() {
        frame.take(new Picture(3, 2, 10));
        byte[] first = frame.luma();

        assertTrue(frame.take(new Picture(3, 2, 50)));

        assertArrayEquals(new byte[] {50, 51, 52, 53, 54, 55}, frame.luma());
        assertSame(first, frame.luma());
    }
}
