package org.sealedlines.verify;

/**
 * Cuándo se enciende y se suelta la cámara: está encendida solo con la
 * pantalla de lectura delante, y cada lectura tiene la suya. Sin clases de
 * Android; quien la usa abre y cierra el dispositivo.
 */
final class CameraGate {
    private boolean on;
    private long ticket;

    /** La lectura de `state` necesita cámara ahora. */
    private static boolean reading(ViewState state, boolean foreground) {
        return foreground && state.screen == ViewState.Screen.SCAN;
    }

    /**
     * `true` si hay que soltar la cámara encendida: ya no se lee, la
     * aplicación no está delante o la lectura es otra.
     */
    boolean release(ViewState state, boolean foreground) {
        if (!on || (reading(state, foreground) && ticket == state.ticket)) {
            return false;
        }
        on = false;
        return true;
    }

    /** `true` si hay que encender una cámara para la lectura de `state`. */
    boolean acquire(ViewState state, boolean foreground) {
        if (on || !reading(state, foreground)) {
            return false;
        }
        on = true;
        ticket = state.ticket;
        return true;
    }
}
