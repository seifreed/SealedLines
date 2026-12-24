package org.sealedlines.verify;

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
            return new String(
                    BoundedInput.read(input, Integer.MAX_VALUE), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
