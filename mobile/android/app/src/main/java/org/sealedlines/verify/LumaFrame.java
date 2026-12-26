package org.sealedlines.verify;

import java.nio.ByteBuffer;

/**
 * Luminancia de la imagen que se analiza, del tamaño pedido a la cámara. Decide
 * si una imagen que llega cabe en él: una de otro tamaño, o cuyo plano no trae
 * todas sus filas, no se copia, ni recortada ni a medias. No conoce Android: la
 * imagen llega como su plano de luminancia.
 */
final class LumaFrame {
    private final int width;
    private final int height;
    private final byte[] luma;

    LumaFrame(int width, int height) {
        this.width = width;
        this.height = height;
        this.luma = new byte[width * height];
    }

    /**
     * Copia la luminancia de la imagen, fila a fila. `false` si no tiene el
     * ancho y el alto pedidos o si el plano no las contiene enteras: entonces
     * no se copia nada y lo que había queda como estaba.
     *
     * @param plane plano de luminancia; se lee desde su principio hasta su límite
     * @param stride bytes de cada fila del plano, que puede traer relleno al final
     */
    boolean take(int imageWidth, int imageHeight, ByteBuffer plane, int stride) {
        if (imageWidth != width || imageHeight != height || !holds(plane.limit(), stride)) {
            return false;
        }
        for (int row = 0; row < height; row++) {
            plane.position(row * stride);
            plane.get(luma, row * width, width);
        }
        return true;
    }

    /** Un plano de `bytes` con filas de `stride` trae todas las filas; la última, sin relleno. */
    private boolean holds(int bytes, int stride) {
        return stride >= width && bytes >= (long) (height - 1) * stride + width;
    }

    /** La luminancia de la última imagen copiada. El búfer se reutiliza. */
    byte[] luma() {
        return luma;
    }
}
