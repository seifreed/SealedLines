package org.sealedlines.verify;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

/** Lectura acotada: nunca más bytes de los que el núcleo va a aceptar. */
final class BoundedInput {
    /** Tamaño de cada lectura parcial. */
    private static final int CHUNK_BYTES = 8 * 1024;

    private BoundedInput() {}

    /** Los primeros `limit` bytes de `input`, o todos si son menos. */
    static byte[] read(InputStream input, int limit) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        byte[] chunk = new byte[CHUNK_BYTES];
        while (bytes.size() < limit) {
            int read = input.read(chunk, 0, Math.min(chunk.length, limit - bytes.size()));
            if (read == -1) {
                break;
            }
            bytes.write(chunk, 0, read);
        }
        return bytes.toByteArray();
    }
}
