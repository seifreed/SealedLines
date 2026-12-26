package org.sealedlines.verify;

import org.json.JSONException;
import org.json.JSONObject;

/** Lo que el núcleo dice de una imagen de la cámara. Inmutable. */
final class ScanEvent {
    enum Status {
        /** Imagen sin códigos, o lectura recién abierta. */
        IDLE,
        /** Faltan tramas. */
        PARTIAL,
        /** Código que no sirve; la lectura sigue. */
        NOTICE,
        /** Envío completo, con su veredicto. */
        COMPLETE
    }

    static final ScanEvent WAITING = new ScanEvent(Status.IDLE, 0, 0, "", null);

    final Status status;
    final int received;
    final int total;
    /** Código del aviso; vacío en otro caso. */
    final String code;
    /** Veredicto del envío completo; `null` en otro caso. */
    final Report report;

    private ScanEvent(Status status, int received, int total, String code, Report report) {
        this.status = status;
        this.received = received;
        this.total = total;
        this.code = code;
        this.report = report;
    }

    /** Veredicto con el que termina la lectura. */
    static ScanEvent complete(Report report) {
        return new ScanEvent(Status.COMPLETE, 0, 0, "", report);
    }

    /**
     * Respuesta del núcleo ya leída. La que no se entiende termina la lectura
     * con un rechazo: seguir esperando escondería el fallo.
     */
    static ScanEvent parse(String json) {
        try {
            return read(Fields.of(json == null ? null : new JSONObject(json)));
        } catch (JSONException | Fields.Unreadable e) {
            return complete(Report.rejected(Report.UNREADABLE));
        }
    }

    private static ScanEvent read(Fields scan) throws Fields.Unreadable {
        switch (scan.text("status")) {
            case "idle":
                scan.only("status");
                return WAITING;
            case "partial":
                scan.only("status", "received", "total");
                int received = scan.integer("received");
                int total = scan.integer("total");
                // Un envío tiene al menos una trama: «0 de 0» no es progreso de nada.
                if (total < 1 || received < 0 || received > total) {
                    throw new Fields.Unreadable();
                }
                return new ScanEvent(Status.PARTIAL, received, total, "", null);
            case "notice":
                scan.only("status", "code");
                return new ScanEvent(Status.NOTICE, 0, 0, scan.name("code"), null);
            case "complete":
                scan.only("status", "report");
                return complete(Report.read(scan.object("report")));
            default:
                throw new Fields.Unreadable();
        }
    }

    /** El mismo progreso o aviso: pintarlo otra vez no cambia nada. */
    boolean sameProgress(ScanEvent other) {
        return status == other.status
                && received == other.received
                && total == other.total
                && code.equals(other.code);
    }
}
