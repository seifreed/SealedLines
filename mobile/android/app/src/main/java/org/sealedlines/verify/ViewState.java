package org.sealedlines.verify;

/**
 * Todo lo que la pantalla enseña en un momento dado. Inmutable: cada cambio es
 * un estado nuevo, y pintarlo dos veces da el mismo resultado.
 */
final class ViewState {
    enum Screen {
        HOME,
        SCAN,
        RESULT
    }

    /** Aviso de la pantalla de inicio. */
    enum Notice {
        NONE,
        WORKING,
        FILE_UNREADABLE,
        CAMERA_DENIED,
        CAMERA_UNAVAILABLE
    }

    /**
     * Petición a la que pertenece el estado. Un resultado del núcleo solo se
     * acepta si llega con el identificador de la petición vigente.
     */
    final long ticket;

    final Screen screen;
    final Notice notice;
    /** Último progreso de la lectura con la cámara. */
    final ScanEvent progress;
    /** Veredicto a la vista; `null` fuera de la pantalla de veredicto. */
    final Report report;
    final Comparison comparison;

    private ViewState(
            long ticket,
            Screen screen,
            Notice notice,
            ScanEvent progress,
            Report report,
            Comparison comparison) {
        this.ticket = ticket;
        this.screen = screen;
        this.notice = notice;
        this.progress = progress;
        this.report = report;
        this.comparison = comparison;
    }

    static ViewState home(long ticket, Notice notice) {
        return new ViewState(
                ticket, Screen.HOME, notice, ScanEvent.WAITING, null, Comparison.NONE);
    }

    static ViewState scan(long ticket) {
        return new ViewState(
                ticket, Screen.SCAN, Notice.NONE, ScanEvent.WAITING, null, Comparison.NONE);
    }

    /** La misma lectura con otro progreso. */
    ViewState scanning(ScanEvent event) {
        return new ViewState(ticket, Screen.SCAN, Notice.NONE, event, null, Comparison.NONE);
    }

    /** El veredicto de la misma petición. */
    ViewState result(Report verdict) {
        return new ViewState(
                ticket, Screen.RESULT, Notice.NONE, ScanEvent.WAITING, verdict, Comparison.NONE);
    }

    /** El mismo veredicto con el resultado de un cotejo. */
    ViewState compared(Comparison result) {
        return new ViewState(ticket, Screen.RESULT, Notice.NONE, progress, report, result);
    }
}
