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

    /** Código con el que el núcleo avisa de que no pudo escribir su respuesta. */
    static final String INTERNAL = "MOBILE_INTERNAL";

    /**
     * Código propio de esta aplicación: la respuesta del núcleo no se entiende
     * entera. Nunca lo envía el núcleo.
     */
    static final String UNREADABLE = "MOBILE_UNREADABLE";

    /**
     * Una posición del recibo: revelada, con alias y texto, o privada. Alias y
     * texto son trozos ({@link Segment}), nunca una cadena que pintar tal cual;
     * los dos son `null` en una posición privada.
     */
    static final class Line {
        final int position;
        final List<Segment> alias;
        final List<Segment> text;

        private Line(int position, List<Segment> alias, List<Segment> text) {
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

    /** Respuesta del núcleo ya leída; lo que no se entiende entero es un rechazo. */
    static Report parse(String json) {
        if (json == null) {
            return rejected(UNREADABLE);
        }
        JSONObject parsed;
        try {
            parsed = new JSONObject(json);
        } catch (JSONException e) {
            return rejected(UNREADABLE);
        }
        return from(parsed);
    }

    /** Veredicto ya separado de su JSON; `null` es un resultado ilegible. */
    static Report from(JSONObject json) {
        try {
            return read(Fields.of(json));
        } catch (Fields.Unreadable e) {
            return rejected(UNREADABLE);
        }
    }

    static Report read(Fields fields) throws Fields.Unreadable {
        switch (fields.text("status")) {
            case "verified":
                fields.only("status", "receiptId", "lines");
                return new Report(
                        Status.VERIFIED,
                        fields.name("receiptId"),
                        lines(fields.list("lines")),
                        "",
                        "");
            case "unsupported":
                fields.only("status", "kind");
                return new Report(
                        Status.UNSUPPORTED, "", new ArrayList<>(), "", fields.name("kind"));
            case "rejected":
                fields.only("status", "code");
                return rejected(fields.name("code"));
            default:
                throw new Fields.Unreadable();
        }
    }

    /**
     * Todas las posiciones del recibo, de la 1 en adelante y sin saltos, como
     * las escribe el núcleo. Una sola que no se entienda invalida el informe:
     * saltársela enseñaría como comprobado un recibo distinto del firmado.
     */
    private static List<Line> lines(JSONArray array) throws Fields.Unreadable {
        if (array.length() == 0) {
            throw new Fields.Unreadable();
        }
        List<Line> lines = new ArrayList<>();
        for (int i = 0; i < array.length(); i++) {
            Fields line = Fields.of(array.optJSONObject(i));
            line.only("position", "alias", "text");
            if (line.integer("position") != i + 1) {
                throw new Fields.Unreadable();
            }
            // Revelada trae alias y texto; privada, ninguno de los dos.
            boolean revealed = line.has("alias") || line.has("text");
            lines.add(
                    new Line(
                            i + 1,
                            revealed ? Segment.read(line.list("alias")) : null,
                            revealed ? Segment.read(line.list("text")) : null));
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
