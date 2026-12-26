package org.sealedlines.verify;

/**
 * Geometría de la vista previa de la cámara: cuánto hay que girar la imagen
 * del sensor para verla derecha y qué tamaño ocupa en pantalla sin deformarse.
 * Sin clases de Android.
 */
final class PreviewGeometry {
    private static final int FULL_TURN = 360;
    private static final int HALF_TURN = 180;

    private PreviewGeometry() {}

    /**
     * Grados, en el sentido de las agujas del reloj, que hay que girar la
     * imagen del sensor para verla derecha en la pantalla.
     *
     * @param sensor orientación del sensor respecto a la posición natural del
     *     dispositivo (`SENSOR_ORIENTATION`): 0, 90, 180 o 270
     * @param display giro de la pantalla respecto a su posición natural, en
     *     grados: 0, 90, 180 o 270
     * @param front la cámara mira hacia la persona
     */
    static int rotation(int sensor, int display, boolean front) {
        int turned = front ? sensor + display : sensor - display;
        return Math.floorMod(turned, FULL_TURN);
    }

    /** La imagen se ve con el ancho y el alto cambiados respecto al sensor. */
    static boolean swapsSides(int rotation) {
        return rotation % HALF_TURN != 0;
    }

    /**
     * Mayor tamaño con la proporción de la imagen que cabe en el hueco:
     * `{ancho, alto}`. Con un hueco sin medida, no ocupa nada.
     *
     * @param imageWidth ancho de la imagen tal como la entrega el sensor
     * @param rotation resultado de {@link #rotation}
     */
    static int[] fit(int width, int height, int imageWidth, int imageHeight, int rotation) {
        boolean swapped = swapsSides(rotation);
        long shownWidth = swapped ? imageHeight : imageWidth;
        long shownHeight = swapped ? imageWidth : imageHeight;
        // Sin alguna de las cuatro medidas no hay nada que ajustar.
        if (Math.min(Math.min(width, height), Math.min(shownWidth, shownHeight)) <= 0) {
            return new int[] {0, 0};
        }
        if (width * shownHeight > height * shownWidth) {
            return new int[] {(int) (height * shownWidth / shownHeight), height};
        }
        return new int[] {width, (int) (width * shownHeight / shownWidth)};
    }
}
