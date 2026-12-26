package org.sealedlines.verify;

import java.io.IOException;
import java.io.InputStream;

/**
 * Bytes de un documento elegido por la persona, hasta el máximo del núcleo.
 * El documento lo sirve otra aplicación, que puede fallar de cualquier manera:
 * todo fallo suyo es un archivo que no se pudo abrir.
 *
 * <p>Solo se lee un documento que otra aplicación entrega (`content:`). La
 * actividad está exportada y cualquiera puede nombrarle otra cosa, como una
 * ruta `file:`, que se leería con los permisos de esta aplicación: eso también
 * es un archivo que no se pudo abrir, y ni siquiera se intenta.
 */
final class DocumentReader implements Presenter.Source {
    /** Apertura del documento en su proveedor. */
    interface Document {
        /** El contenido, o `null` si el proveedor no lo entrega. */
        InputStream open() throws IOException;
    }

    /** Esquema de un documento entregado por su proveedor. */
    private static final String HANDED_OVER = "content";

    private final String scheme;
    private final Document document;

    /**
     * @param scheme esquema de la dirección del documento, tal como llega;
     *     `null` si no trae
     */
    DocumentReader(String scheme, Document document) {
        this.scheme = scheme;
        this.document = document;
    }

    @Override
    public byte[] read(int limit) throws IOException {
        if (!HANDED_OVER.equals(scheme)) {
            throw new IOException("No es un documento entregado por otra aplicación");
        }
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
