package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.ByteBuffer;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

class LumaFrameTest {
    private static final byte[] FIRST = {10, 11, 12, 13, 14, 15};

    private final LumaFrame frame = new LumaFrame(3, 2);

    /**
     * Plano de `bytes` bytes con filas de `stride`: cada píxel vale `first`
     * más su lugar en la imagen, y el relleno de cada fila vale -1.
     */
    private static ByteBuffer plane(int width, int stride, int bytes, int first) {
        byte[] content = new byte[bytes];
        for (int at = 0; at < bytes; at++) {
            int column = at % stride;
            content[at] = (byte) (column < width ? first + at / stride * width + column : -1);
        }
        return ByteBuffer.wrap(content);
    }

    /** Plano justo de una imagen de ese tamaño, sin relleno. */
    private static ByteBuffer plane(int width, int height, int first) {
        return plane(width, width, width * height, first);
    }

    @Test
    void imageOfTheRequestedSizeIsCopiedRowByRow() {
        assertTrue(frame.take(3, 2, plane(3, 2, 10), 3));

        assertArrayEquals(FIRST, frame.luma());
    }

    /** Las filas del plano pueden traer relleno; la última, no. */
    @ParameterizedTest
    @CsvSource({"4, 7", "4, 8", "5, 8", "5, 10", "8, 11", "3, 7"})
    void paddingAtTheEndOfEachRowIsLeftOut(int stride, int bytes) {
        assertTrue(frame.take(3, 2, plane(3, stride, bytes, 10), stride));

        assertArrayEquals(FIRST, frame.luma());
    }

    /** Hallazgo M5: la cámara entrega otro tamaño que el pedido. */
    @ParameterizedTest
    @CsvSource({"4, 2", "3, 3", "2, 2", "3, 1", "1, 1", "0, 0", "640, 480", "2, 3", "6, 1", "1, 6"})
    void imageOfAnotherSizeIsRefusedAndNothingIsCopied(int width, int height) {
        frame.take(3, 2, plane(3, 2, 10), 3);

        // El plano es lo bastante grande para cualquiera de los dos tamaños.
        assertFalse(frame.take(width, height, plane(640, 480, 100), Math.max(width, 3)));

        assertArrayEquals(FIRST, frame.luma());
    }

    /**
     * Auditoría 14: un plano sin todas sus filas, o con filas más cortas que
     * la imagen, se rechaza entero en vez de fallar a media copia.
     */
    @ParameterizedTest
    @CsvSource({"3, 5", "3, 0", "4, 6", "5, 7", "2, 6", "2, 5", "1, 6", "0, 6", "-3, 6"})
    void planeThatDoesNotHoldEveryRowIsRefusedAndNothingIsCopied(int stride, int bytes) {
        frame.take(3, 2, plane(3, 2, 10), 3);

        assertFalse(frame.take(3, 2, plane(3, Math.max(stride, 1), bytes, 100), stride));

        assertArrayEquals(FIRST, frame.luma());
    }

    /** El alto no cabe en un `int` al multiplicarlo por la fila: no se desborda. */
    @Test
    void sizeOfAPlaneIsNotComputedWithOverflow() {
        LumaFrame tall = new LumaFrame(1, 3);
        tall.take(1, 3, plane(1, 3, 10), 1);

        assertFalse(tall.take(1, 3, plane(1, 1, 3, 100), Integer.MAX_VALUE));

        assertArrayEquals(new byte[] {10, 11, 12}, tall.luma());
    }

    @Test
    void nextImageReplacesThePreviousOneInTheSameBuffer() {
        frame.take(3, 2, plane(3, 2, 10), 3);
        byte[] first = frame.luma();

        assertTrue(frame.take(3, 2, plane(3, 2, 50), 3));

        assertArrayEquals(new byte[] {50, 51, 52, 53, 54, 55}, frame.luma());
        assertSame(first, frame.luma());
    }
}
