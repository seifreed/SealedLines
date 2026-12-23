package org.sealedlines.verify;

import org.json.JSONException;
import org.json.JSONObject;

/** Resultado de cotejar la referencia dictada por la fuente. Inmutable. */
final class Comparison {
    enum Status {
        /** Todavía no se ha cotejado nada. */
        NONE,
        MATCHED,
        MISMATCH,
        /** No hay ningún recibo comprobado con el que cotejar. */
        UNAVAILABLE
    }

    static final Comparison NONE = new Comparison(Status.NONE, "");
    private static final Comparison UNAVAILABLE = new Comparison(Status.UNAVAILABLE, "");

    final Status status;
    /** Código del rechazo si las referencias difieren; vacío en otro caso. */
    final String code;

    private Comparison(Status status, String code) {
        this.status = status;
        this.code = code;
    }

    static Comparison parse(String json) {
        JSONObject compared;
        try {
            compared = new JSONObject(json);
        } catch (JSONException e) {
            return UNAVAILABLE;
        }
        switch (compared.optString("status")) {
            case "matched":
                return new Comparison(Status.MATCHED, "");
            case "mismatch":
                return new Comparison(Status.MISMATCH, compared.optString("code"));
            default:
                return UNAVAILABLE;
        }
    }
}
