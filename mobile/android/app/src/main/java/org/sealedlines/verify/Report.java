package org.sealedlines.verify;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Veredicto del núcleo sobre un archivo de intercambio, ya leído de su JSON.
 * Inmutable. Lo que no se entiende es un rechazo, nunca una entrega comprobada.
 */
final class Report {
    enum Status {
        VERIFIED,
        UNSUPPORTED,
        REJECTED
    }

    /** Código de un resultado que esta aplicación no sabe leer. */
    static final String INTERNAL = "MOBILE_INTERNAL";

    /** Una posición del recibo: revelada, con alias y texto, o privada. */
    static final class Line {
        final int position;
        final String alias;
        final String text;

        private Line(int position, String alias, String text) {
            this.position = position;
            this.alias = alias;
            this.text = text;
        }

        boolean revealed() {
            return text != null;
        }
    }

    final Status status;
    /** Referencia del recibo; vacía si no está comprobado. */
    final String receiptId;
    /** Todas las posiciones del recibo comprobado, en orden. */
    final List<Line> lines;
    /** Código del rechazo; vacío en otro caso. */
    final String code;
    /** Clase del archivo que no es una entrega inicial; vacía en otro caso. */
    final String kind;

    private Report(Status status, String receiptId, List<Line> lines, String code, String kind) {
        this.status = status;
        this.receiptId = receiptId;
        this.lines = Collections.unmodifiableList(lines);
        this.code = code;
        this.kind = kind;
    }

    static Report rejected(String code) {
        return new Report(Status.REJECTED, "", new ArrayList<>(), code, "");
    }

    static Report parse(String json) {
        try {
            return from(new JSONObject(json));
        } catch (JSONException e) {
            return rejected(INTERNAL);
        }
    }

    /** Veredicto ya separado de su JSON; `null` es un resultado ilegible. */
    static Report from(JSONObject json) {
        String status = json == null ? "" : json.optString("status");
        String receiptId = json == null ? "" : json.optString("receiptId");
        if ("verified".equals(status) && !receiptId.isEmpty()) {
            return new Report(Status.VERIFIED, receiptId, lines(json.optJSONArray("lines")), "", "");
        }
        if ("unsupported".equals(status)) {
            return new Report(
                    Status.UNSUPPORTED, "", new ArrayList<>(), "", json.optString("kind"));
        }
        if ("rejected".equals(status)) {
            return rejected(json.optString("code", INTERNAL));
        }
        return rejected(INTERNAL);
    }

    private static List<Line> lines(JSONArray array) {
        List<Line> lines = new ArrayList<>();
        for (int i = 0; array != null && i < array.length(); i++) {
            JSONObject line = array.optJSONObject(i);
            if (line == null) {
                continue;
            }
            boolean revealed = line.has("text");
            lines.add(
                    new Line(
                            line.optInt("position"),
                            revealed ? line.optString("alias") : null,
                            revealed ? line.optString("text") : null));
        }
        return lines;
    }

    /** Posiciones con el mensaje a la vista. */
    int revealed() {
        int count = 0;
        for (Line line : lines) {
            count += line.revealed() ? 1 : 0;
        }
        return count;
    }

    /** Posiciones que siguen privadas. */
    int hidden() {
        return lines.size() - revealed();
    }
}
