package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import org.junit.jupiter.api.Test;

class BoundedInputTest {
    private static byte[] bytes(int length) {
        byte[] bytes = new byte[length];
        for (int i = 0; i < length; i++) {
            bytes[i] = (byte) i;
        }
        return bytes;
    }

    @Test
    void shortInputIsReadWhole() throws IOException {
        byte[] content = bytes(20_000);

        assertArrayEquals(content, BoundedInput.read(new ByteArrayInputStream(content), 50_000));
    }

    @Test
    void emptyInputIsEmpty() throws IOException {
        assertEquals(0, BoundedInput.read(new ByteArrayInputStream(new byte[0]), 10).length);
    }

    @Test
    void longInputStopsExactlyAtTheLimit() throws IOException {
        ByteArrayInputStream input = new ByteArrayInputStream(bytes(30_000));

        assertEquals(20_001, BoundedInput.read(input, 20_001).length);
    }

    @Test
    void endlessInputIsNeverReadPastTheLimit() throws IOException {
        int[] served = {0};
        InputStream endless =
                new InputStream() {
                    @Override
                    public int read() {
                        served[0]++;
                        return 0;
                    }
                };

        assertEquals(10_000, BoundedInput.read(endless, 10_000).length);
        assertEquals(10_000, served[0]);
    }

    @Test
    void providerThatServesAFewBytesAtATimeIsReadWhole() throws IOException {
        byte[] content = bytes(1_000);
        InputStream trickle =
                new ByteArrayInputStream(content) {
                    @Override
                    public synchronized int read(byte[] target, int offset, int length) {
                        return super.read(target, offset, Math.min(length, 7));
                    }
                };

        assertArrayEquals(content, BoundedInput.read(trickle, 5_000));
    }
}
