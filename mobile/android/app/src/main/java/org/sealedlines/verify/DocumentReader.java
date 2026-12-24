package org.sealedlines.verify;

import java.io.IOException;
import java.io.InputStream;

/**
 * Bytes de un documento elegido por la persona, hasta el máximo del núcleo.
 * El documento lo sirve otra aplicación, que puede fallar de cualquier manera:
 * todo fallo suyo es un archivo que no se pudo abrir.
 */
final class DocumentReader implements Presenter.Source {
    /** Apertura del documento en su proveedor. */
    interface Document {
        /** El contenido, o `null` si el proveedor no lo entrega. */
        InputStream open() throws IOException;
    }

    private final Document document;

    DocumentReader(Document document) {
        this.document = document;
    }

    @Override
    public byte[] read(int limit) throws IOException {
        try (InputStream input = document.open()) {
            if (input == null) {
                throw new IOException("El proveedor no entrega el documento");
            }
            return BoundedInput.read(input, limit);
        } catch (RuntimeException e) {
            // El proveedor es código ajeno y sus excepciones cruzan hasta aquí:
            // permiso retirado, argumento que no acepta o un fallo suyo.
            throw new IOException(e);
        }
    }
}
