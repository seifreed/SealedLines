package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.NullSource;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * Hallazgo 23 de la cuarta auditoría: el documento lo sirve otra aplicación y
 * cualquier fallo suyo es un archivo que no se pudo abrir, no un cierre.
 */
class DocumentReaderTest {
    /** Contenido que anota si se cerró. */
    private static final class Tracked extends ByteArrayInputStream {
        boolean closed;

        Tracked(byte[] bytes) {
            super(bytes);
        }

        @Override
        public void close() {
            closed = true;
        }
    }

    /** Lector de un documento entregado por otra aplicación (`content:`). */
    private static DocumentReader handedOver(DocumentReader.Document document) {
        return new DocumentReader("content", document);
    }

    @Test
    void documentIsReadAndClosed() throws IOException {
        Tracked content = new Tracked(new byte[] {1, 2, 3});

        byte[] read = handedOver(() -> content).read(10);

        assertArrayEquals(new byte[] {1, 2, 3}, read);
        assertTrue(content.closed);
    }

    @Test
    void documentIsReadOnlyUpToTheLimit() throws IOException {
        Tracked content = new Tracked(new byte[] {1, 2, 3});

        assertArrayEquals(new byte[] {1, 2}, handedOver(() -> content).read(2));
    }

    /** Es un fallo de lectura dicho como tal, no un fallo interno envuelto. */
    @Test
    void providerThatGivesNothingIsAReadFailure() {
        IOException failure =
                assertThrows(IOException.class, () -> handedOver(() -> null).read(10));

        assertNull(failure.getCause());
    }

    @Test
    void providerThatCannotFindTheDocumentIsAReadFailure() {
        DocumentReader reader =
                handedOver(
                        () -> {
                            throw new FileNotFoundException("no existe");
                        });

        assertThrows(FileNotFoundException.class, () -> reader.read(10));
    }

    @Test
    void permissionWithdrawnIsAReadFailure() {
        SecurityException denied = new SecurityException("sin permiso");
        DocumentReader reader =
                handedOver(
                        () -> {
                            throw denied;
                        });

        assertSame(denied, assertThrows(IOException.class, () -> reader.read(10)).getCause());
    }

    @Test
    void providerThatThrowsWhileOpeningIsAReadFailure() {
        for (RuntimeException failure :
                new RuntimeException[] {
                    new IllegalArgumentException("uri desconocido"),
                    new NullPointerException("fallo del proveedor"),
                    new UnsupportedOperationException("no abre archivos"),
                    new IllegalStateException("proveedor cerrado")
                }) {
            DocumentReader reader =
                    handedOver(
                            () -> {
                                throw failure;
                            });

            assertSame(failure, assertThrows(IOException.class, () -> reader.read(10)).getCause());
        }
    }

    @Test
    void providerThatThrowsWhileReadingIsAReadFailureAndItsContentIsClosed() {
        boolean[] closed = new boolean[1];
        InputStream broken =
                new InputStream() {
                    @Override
                    public int read() {
                        throw new IllegalStateException("tubería rota");
                    }

                    @Override
                    public void close() {
                        closed[0] = true;
                    }
                };

        assertThrows(IOException.class, () -> handedOver(() -> broken).read(10));
        assertTrue(closed[0]);
    }

    @Test
    void providerThatThrowsWhileClosingIsAReadFailure() {
        InputStream stubborn =
                new ByteArrayInputStream(new byte[] {1}) {
                    @Override
                    public void close() {
                        throw new IllegalStateException("no se deja cerrar");
                    }
                };

        assertThrows(IOException.class, () -> handedOver(() -> stubborn).read(10));
    }

    /**
     * Menor 7 de la auditoría 14: la actividad está exportada y cualquiera
     * puede nombrarle algo que no es un documento entregado, como una ruta
     * `file:` que se leería con los permisos de esta aplicación. Ni se abre.
     */
    @ParameterizedTest
    @NullSource
    @ValueSource(
            strings = {
                "file",
                "",
                "CONTENT",
                "Content",
                "content ",
                " content",
                "contents",
                "conten",
                "android.resource",
                "http",
                "https"
            })
    void whatIsNotADocumentHandedOverByAnotherAppIsNotEvenOpened(String scheme) {
        boolean[] opened = new boolean[1];
        DocumentReader reader =
                new DocumentReader(
                        scheme,
                        () -> {
                            opened[0] = true;
                            return new ByteArrayInputStream(new byte[] {1});
                        });

        assertThrows(IOException.class, () -> reader.read(10));
        assertFalse(opened[0]);
    }

    /** De punta a punta: la aplicación vuelve al inicio con su aviso. */
    @Test
    void failingProviderLeavesTheAppAtHomeWithItsNotice() {
        Presenter presenter =
                new Presenter(
                        new Presenter.Engine() {
                            @Override
                            public int fileLimit() {
                                return 10;
                            }

                            @Override
                            public int pixelLimit() {
                                return 1;
                            }

                            @Override
                            public Report openFile(byte[] bytes) {
                                throw new AssertionError("no hay nada que comprobar");
                            }

                            @Override
                            public ScanEvent scanFrame(int width, int height, byte[] luma) {
                                throw new AssertionError("no se lee con la cámara");
                            }

                            @Override
                            public Comparison compare(String reference) {
                                throw new AssertionError("no se coteja");
                            }

                            @Override
                            public void reset() {}
                        },
                        new AtomicLong(),
                        Runnable::run,
                        Runnable::run,
                        Runnable::run);

        presenter.open(
                handedOver(
                        () -> {
                            throw new IllegalArgumentException("proveedor ajeno");
                        }));

        assertSame(ViewState.Screen.HOME, presenter.state().screen);
        assertSame(ViewState.Notice.FILE_UNREADABLE, presenter.state().notice);
    }
}
