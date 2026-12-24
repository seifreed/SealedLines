package org.sealedlines.verify;

/**
 * Luminancia de la imagen que se analiza, del tamaño pedido a la cámara. Decide
 * si una imagen que llega cabe en él: una de otro tamaño no se copia, ni
 * recortada ni a medias. No conoce Android: la imagen llega como filas.
 */
final class LumaFrame {
    /** Lo único que aquí importa de una imagen: su tamaño y sus filas de luminancia. */
    interface Source {
        int width();

        int height();

        /** Copia la fila `row` entera en `into`, a partir de `offset`. */
        void row(int row, byte[] into, int offset);
    }

    private final int width;
    private final int height;
    private final byte[] luma;

    LumaFrame(int width, int height) {
        this.width = width;
        this.height = height;
        this.luma = new byte[width * height];
    }

    /**
     * Copia la luminancia de la imagen. `false` si no tiene el ancho y el
     * alto pedidos: entonces no se copia nada y lo que había queda como estaba.
     */
    boolean take(Source image) {
        if (image.width() != width || image.height() != height) {
            return false;
        }
        for (int row = 0; row < height; row++) {
            image.row(row, luma, row * width);
        }
        return true;
    }

    /** La luminancia de la última imagen copiada. El búfer se reutiliza. */
    byte[] luma() {
        return luma;
    }
}
