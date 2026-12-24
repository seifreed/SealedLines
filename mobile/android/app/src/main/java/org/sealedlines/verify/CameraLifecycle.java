package org.sealedlines.verify;

/**
 * Vida del dispositivo de cámara de una lectura. La apertura es asíncrona: el
 * dispositivo puede llegar cuando la lectura ya ha terminado, y entonces se
 * cierra al llegar. Garantiza que todo dispositivo entregado se cierra
 * exactamente una vez. Se usa desde un solo hilo.
 */
final class CameraLifecycle {
    /** Lo único que aquí importa de un dispositivo: que se puede cerrar. */
    interface Device {
        void close();
    }

    private enum Phase {
        IDLE,
        OPENING,
        OPEN,
        ENDED
    }

    private Phase phase = Phase.IDLE;
    private Device device;

    /** Empieza la lectura. `true` si hay que pedir la apertura. */
    boolean begin() {
        if (phase != Phase.IDLE) {
            return false;
        }
        phase = Phase.OPENING;
        return true;
    }

    /**
     * Llega el dispositivo pedido. `true` si la lectura lo esperaba y se queda
     * con él; `false` si ya había terminado, y entonces queda cerrado.
     */
    boolean opened(Device arrived) {
        if (phase != Phase.OPENING) {
            arrived.close();
            return false;
        }
        phase = Phase.OPEN;
        device = arrived;
        return true;
    }

    /**
     * Termina la lectura: cierra el dispositivo si lo tiene. Si aún no ha
     * llegado, se cerrará en {@link #opened}. Se puede llamar varias veces.
     */
    void end() {
        Device held = device;
        device = null;
        phase = Phase.ENDED;
        if (held != null) {
            held.close();
        }
    }

    /**
     * Termina la lectura porque la cámara ha fallado. `true` si estaba en
     * curso, pedida o abierta, y hay que avisar a quien lee; `false` si ya
     * había terminado o no había empezado: el aviso se da una sola vez.
     */
    boolean fail() {
        boolean wasReading = phase == Phase.OPENING || phase == Phase.OPEN;
        end();
        return wasReading;
    }

    /** Hay un dispositivo abierto y en uso. */
    boolean open() {
        return phase == Phase.OPEN;
    }
}
