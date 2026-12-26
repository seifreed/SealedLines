package org.sealedlines.verify;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;

/**
 * Ejemplos del contrato con el núcleo (`src/test/resources/contract`). Las
 * pruebas de `crates/verifier` afirman que el núcleo escribe exactamente esos
 * bytes; aquí se afirma que la aplicación los entiende.
 */
final class Contract {
    private Contract() {}

    static String read(String name) {
        try (InputStream input = Contract.class.getResourceAsStream("/contract/" + name)) {
            if (input == null) {
                throw new IllegalArgumentException("Falta el ejemplo " + name);
            }
            return text(input);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /**
     * Todo el contenido, como texto. Las pruebas leen sus recursos por su
     * cuenta, sin la lectura acotada de la aplicación: si dependieran de ella,
     * un fallo suyo se vería en todas y no en la que la prueba.
     */
    static String text(InputStream input) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        byte[] chunk = new byte[4096];
        for (int read = input.read(chunk); read != -1; read = input.read(chunk)) {
            bytes.write(chunk, 0, read);
        }
        return new String(bytes.toByteArray(), StandardCharsets.UTF_8);
    }
}
