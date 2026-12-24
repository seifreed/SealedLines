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
        UNAVAILABLE,
        /** El cotejo no se pudo hacer o su respuesta no se entiende. */
        FAILED
    }

    static final Comparison NONE = new Comparison(Status.NONE, "");
    private static final Comparison UNAVAILABLE = new Comparison(Status.UNAVAILABLE, "");

    final Status status;
    /** Código del rechazo si las referencias difieren o el cotejo falla; si no, vacío. */
    final String code;

    private Comparison(Status status, String code) {
        this.status = status;
        this.code = code;
    }

    /** Cotejo que no se pudo hacer, con el código de su motivo. */
    static Comparison failed(String code) {
        return new Comparison(Status.FAILED, code);
    }

    /** Respuesta del núcleo ya leída; la que no se entiende nunca es una coincidencia. */
    static Comparison parse(String json) {
        try {
            return read(Fields.of(json == null ? null : new JSONObject(json)));
        } catch (JSONException | Fields.Unreadable e) {
            return failed(Report.UNREADABLE);
        }
    }

    private static Comparison read(Fields compared) throws Fields.Unreadable {
        switch (compared.text("status")) {
            case "matched":
                compared.only("status");
                return new Comparison(Status.MATCHED, "");
            case "mismatch":
                compared.only("status", "code");
                return new Comparison(Status.MISMATCH, compared.name("code"));
            case "unavailable":
                compared.only("status");
                return UNAVAILABLE;
            default:
                throw new Fields.Unreadable();
        }
    }
}
