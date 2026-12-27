package org.sealedlines.verify;

/**
 * El verificador del núcleo Rust, tal como lo usa el estado de la aplicación.
 * El núcleo contesta con proyecciones JSON. Este adaptador no las lee: se las
 * entrega a {@link Report#parse}, {@link ScanEvent#parse} y
 * {@link Comparison#parse}, que son la única forma de construir cada
 * respuesta, y lo que no se entiende entero sale de ellas ya como rechazo o
 * como cotejo fallido.
 */
final class NativeEngine implements Presenter.Engine {
    @Override
    public int fileLimit() {
        return Core.fileLimit();
    }

    @Override
    public int pixelLimit() {
        return Core.pixelLimit();
    }

    @Override
    public Report openFile(byte[] bytes) {
        return Report.parse(Core.openFile(bytes));
    }

    @Override
    public ScanEvent scanFrame(int width, int height, byte[] luma) {
        return ScanEvent.parse(Core.scanFrame(width, height, luma));
    }

    @Override
    public Comparison compare(String reference) {
        return Comparison.parse(Core.compare(reference));
    }

    @Override
    public void reset() {
        Core.reset();
    }
}
