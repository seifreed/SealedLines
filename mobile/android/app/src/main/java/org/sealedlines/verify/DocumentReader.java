package org.sealedlines.verify;

import android.content.ContentResolver;
import android.net.Uri;
import java.io.IOException;
import java.io.InputStream;

/** Bytes de un documento elegido por la persona, hasta el máximo del núcleo. */
final class DocumentReader implements Presenter.Source {
    private final ContentResolver resolver;
    private final Uri uri;

    DocumentReader(ContentResolver resolver, Uri uri) {
        this.resolver = resolver;
        this.uri = uri;
    }

    @Override
    public byte[] read() throws IOException {
        try (InputStream input = resolver.openInputStream(uri)) {
            if (input == null) {
                throw new IOException("El proveedor no entrega el documento");
            }
            return BoundedInput.read(input, Core.fileLimit());
        } catch (SecurityException e) {
            // El permiso de lectura del documento ya no está concedido.
            throw new IOException(e);
        }
    }
}
