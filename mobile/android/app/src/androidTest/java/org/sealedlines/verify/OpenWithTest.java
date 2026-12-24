package org.sealedlines.verify;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.app.Instrumentation;
import android.os.ParcelFileDescriptor;
import androidx.test.platform.app.InstrumentationRegistry;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import org.junit.Test;

/**
 * «Abrir con»: para qué documentos de otra aplicación ofrece el sistema
 * SealedLines Verify, según el manifiesto instalado. Quien entrega el
 * documento decide su ruta y su tipo: unas aplicaciones conservan el nombre
 * del archivo en la ruta y otras solo dan un número y el tipo genérico de un
 * archivo cuya extensión el sistema no conoce.
 */
public class OpenWithTest {
    private static final String UNKNOWN_FILE = "application/octet-stream";

    private final Instrumentation instrumentation = InstrumentationRegistry.getInstrumentation();
    private final String application = instrumentation.getTargetContext().getPackageName();

    /** El sistema ofrece la aplicación para ver ese documento de otra aplicación. */
    private boolean offered(String path, String type) throws IOException {
        return resolves("content://otra.aplicacion.documentos" + path, type);
    }

    /**
     * Lo que resuelve el gestor de paquetes del dispositivo para «ver» ese
     * documento con una actividad que se pueda elegir en «Abrir con»
     * (categoría `DEFAULT`), limitado a esta aplicación. Se pregunta con la
     * orden del sistema, que responde con la actividad o con que no hay
     * ninguna; cualquier otra respuesta es un fallo de la prueba.
     */
    private boolean resolves(String document, String type) throws IOException {
        String command =
                "cmd package resolve-activity --brief -a android.intent.action.VIEW"
                        + " -c android.intent.category.DEFAULT -d "
                        + document
                        + (type == null ? "" : " -t " + type)
                        + " "
                        + application;
        String answer = shell(command);
        boolean found = answer.contains(application + "/.MainActivity");
        assertTrue(command + ": " + answer, found || answer.contains("No activity found"));
        return found;
    }

    private String shell(String command) throws IOException {
        ByteArrayOutputStream answer = new ByteArrayOutputStream();
        try (InputStream output =
                new ParcelFileDescriptor.AutoCloseInputStream(
                        instrumentation.getUiAutomation().executeShellCommand(command))) {
            byte[] chunk = new byte[1024];
            for (int read = output.read(chunk); read != -1; read = output.read(chunk)) {
                answer.write(chunk, 0, read);
            }
        }
        return answer.toString(StandardCharsets.UTF_8.name());
    }

    @Test
    public void fileNamedAsADeliveryIsOfferedWhateverTypeItsProviderGives() throws IOException {
        assertTrue(offered("/entrega.slines", UNKNOWN_FILE));
        assertTrue(offered("/entrega.slines", "text/plain"));
        assertTrue(offered("/entrega.slines", "application/json"));
        assertTrue(offered("/descargas/entrega.slines", UNKNOWN_FILE));
    }

    @Test
    public void fileNamedAsADeliveryIsOfferedWhenItsProviderGivesNoType() throws IOException {
        assertTrue(offered("/entrega.slines", null));
        assertTrue(offered("/mi.entrega.v2.slines", null));
    }

    /** Opcional 11 de la sexta auditoría: nombres y carpetas con más puntos. */
    @Test
    public void fileNameWithSeveralDotsIsOffered() throws IOException {
        assertTrue(offered("/mi.entrega.slines", "text/plain"));
        assertTrue(offered("/mi.entrega.v2.slines", "text/plain"));
        assertTrue(offered("/2026.12.24.entrega.de.prueba.slines", "text/plain"));
        assertTrue(offered("/a.b.c.d.e.f.g.entrega.slines", "text/plain"));
        assertTrue(
                offered(
                        "/document/primary:Android/data/com.example.app/files/mi.entrega.v2.slines",
                        "text/plain"));
    }

    /** Opcional 11: proveedores que no ponen el nombre del archivo en la ruta. */
    @Test
    public void fileWithoutANameInItsPathIsOfferedByTheTypeOfAnUnknownFile() throws IOException {
        assertTrue(offered("/document/1234", UNKNOWN_FILE));
        assertTrue(offered("/item/8b1f", UNKNOWN_FILE));
        assertTrue(offered("", UNKNOWN_FILE));
    }

    /** El límite del filtro por nombre: ocho puntos. Con el tipo desconocido se ofrece igual. */
    @Test
    public void fileNameWithMoreDotsThanTheFilterCountsIsOfferedOnlyByItsType()
            throws IOException {
        assertFalse(offered("/a.b.c.d.e.f.g.h.entrega.slines", "text/plain"));
        assertTrue(offered("/a.b.c.d.e.f.g.h.entrega.slines", UNKNOWN_FILE));
    }

    @Test
    public void otherDocumentsAreNotOffered() throws IOException {
        assertFalse(offered("/foto.png", "image/png"));
        assertFalse(offered("/document/1234", "image/png"));
        assertFalse(offered("/document/1234", "application/pdf"));
        assertFalse(offered("/document/1234", null));
        assertFalse(offered("/notas.txt", "text/plain"));
        assertFalse(offered("/entrega.slines.txt", "text/plain"));
        assertFalse(offered("/entrega.slines/copia.txt", "text/plain"));
    }

    @Test
    public void onlyDocumentsHandedOverByAnotherAppAreOffered() throws IOException {
        assertFalse(resolves("file:///storage/emulated/0/Download/entrega.slines", UNKNOWN_FILE));
        assertFalse(resolves("file:///storage/emulated/0/Download/entrega.slines", null));
        assertFalse(resolves("https://example.org/entrega.slines", null));
    }
}
