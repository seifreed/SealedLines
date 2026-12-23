package org.sealedlines.verify;

/**
 * Núcleo Rust de SealedLines: el mismo verificador que usa el escritorio.
 * Cada método devuelve una proyección JSON; aquí no se decide nada.
 */
final class Core {
    static {
        System.loadLibrary("sealedlines_mobile");
    }

    private Core() {}

    /** Bytes que se leen de un archivo como máximo. */
    static native int fileLimit();

    /** Píxeles que admite el lector en una imagen de cámara. */
    static native int pixelLimit();

    /** Veredicto de un archivo de intercambio. */
    static native String openFile(byte[] bytes);

    /** Progreso o veredicto tras analizar una imagen de luminancia. */
    static native String scanFrame(int width, int height, byte[] luma);

    /** Coteja la referencia dictada con la del recibo comprobado. */
    static native String compare(String reference);

    /** Olvida el recibo comprobado y la lectura en curso. */
    static native void reset();
}
