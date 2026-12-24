package org.sealedlines.verify;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Proveedor de documentos de otra aplicación (el paquete de pruebas, con su
 * propio proceso y su propio usuario). Sirve los ejemplos públicos y, según la
 * ruta, falla como puede fallar un proveedor ajeno.
 */
public final class ForeignDocuments extends ContentProvider {
    private static final String AUTHORITY = "org.sealedlines.verify.test.documents";
    /** Distancia al final de un carácter que cae dentro de la firma. */
    private static final int SIGNATURE_FROM_END = 40;

    /** Documento que se entrega bien: un ejemplo de `examples/`. */
    static Uri example(String path) {
        return Uri.parse("content://" + AUTHORITY + "/example/" + path);
    }

    /** El mismo ejemplo con un carácter de la firma cambiado. */
    static Uri altered(String path) {
        return Uri.parse("content://" + AUTHORITY + "/altered/" + path);
    }

    /** Documento cuyo proveedor lanza una excepción que cruza de proceso. */
    static Uri throwing(String exception) {
        return Uri.parse("content://" + AUTHORITY + "/throws/" + exception + "/entrega.slines");
    }

    /** Documento que el proveedor dice no tener. */
    static Uri missing() {
        return Uri.parse("content://" + AUTHORITY + "/missing/entrega.slines");
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        String path = String.valueOf(uri.getPath());
        if (path.startsWith("/throws/IllegalStateException/")) {
            throw new IllegalStateException("proveedor ajeno roto");
        }
        if (path.startsWith("/throws/IllegalArgumentException/")) {
            throw new IllegalArgumentException("proveedor ajeno que no acepta la ruta");
        }
        if (path.startsWith("/throws/NullPointerException/")) {
            throw new NullPointerException("proveedor ajeno con un fallo");
        }
        if (path.startsWith("/throws/UnsupportedOperationException/")) {
            throw new UnsupportedOperationException("proveedor ajeno que no abre archivos");
        }
        if (path.startsWith("/throws/SecurityException/")) {
            throw new SecurityException("proveedor ajeno que retira el permiso");
        }
        boolean altered = path.startsWith("/altered/");
        if (!altered && !path.startsWith("/example/")) {
            throw new FileNotFoundException("no existe");
        }
        String asset = path.substring(path.indexOf('/', 1) + 1);
        return ParcelFileDescriptor.open(copy(asset, altered), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    /** Copia del ejemplo, tal cual o alterada, en la caché de este proveedor. */
    private File copy(String asset, boolean altered) throws FileNotFoundException {
        String name = (altered ? "alterado_" : "") + asset.replace('/', '_');
        File target = new File(getContext().getCacheDir(), name);
        try (InputStream input = getContext().getAssets().open(asset);
                OutputStream output = new FileOutputStream(target)) {
            byte[] bytes = new byte[input.available()];
            for (int read = 0; read < bytes.length; ) {
                int more = input.read(bytes, read, bytes.length - read);
                if (more == -1) {
                    throw new IOException("ejemplo truncado");
                }
                read += more;
            }
            if (altered) {
                int signature = bytes.length - SIGNATURE_FROM_END;
                bytes[signature] = (byte) (bytes[signature] == 'A' ? 'B' : 'A');
            }
            output.write(bytes);
        } catch (IOException e) {
            throw new FileNotFoundException(asset);
        }
        return target;
    }

    @Override
    public String getType(Uri uri) {
        return "application/octet-stream";
    }

    @Override
    public Cursor query(
            Uri uri, String[] projection, String selection, String[] arguments, String order) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] arguments) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] arguments) {
        return 0;
    }
}
