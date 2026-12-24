package org.sealedlines.verify;

/** El verificador del núcleo Rust, tal como lo usa el estado de la aplicación. */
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
    public String openFile(byte[] bytes) {
        return Core.openFile(bytes);
    }

    @Override
    public String scanFrame(int width, int height, byte[] luma) {
        return Core.scanFrame(width, height, luma);
    }

    @Override
    public String compare(String reference) {
        return Core.compare(reference);
    }

    @Override
    public void reset() {
        Core.reset();
    }
}
