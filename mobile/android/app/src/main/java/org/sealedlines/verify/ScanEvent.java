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

    static ScanEvent parse(String json) {
        JSONObject scan;
        try {
            scan = new JSONObject(json);
        } catch (JSONException e) {
            return WAITING;
        }
        switch (scan.optString("status")) {
            case "partial":
                return new ScanEvent(
                        Status.PARTIAL, scan.optInt("received"), scan.optInt("total"), "", null);
            case "notice":
                return new ScanEvent(Status.NOTICE, 0, 0, scan.optString("code"), null);
            case "complete":
                return new ScanEvent(
                        Status.COMPLETE, 0, 0, "", Report.from(scan.optJSONObject("report")));
            default:
                return WAITING;
        }
    }
}
