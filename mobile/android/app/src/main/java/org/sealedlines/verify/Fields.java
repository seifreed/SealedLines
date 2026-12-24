package org.sealedlines.verify;

import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Lectura estricta de un objeto JSON del núcleo: solo los campos esperados y
 * cada uno con su tipo. Nada se convierte ni se sustituye por un valor por
 * defecto; lo que no encaja es {@link Unreadable}.
 */
final class Fields {
    /** La respuesta del núcleo no es la que esta aplicación sabe leer. */
    static final class Unreadable extends Exception {
        private static final long serialVersionUID = 1L;

        Unreadable() {
            super(null, null, false, false);
        }
    }

    private final JSONObject json;

    private Fields(JSONObject json) {
        this.json = json;
    }

    /** El objeto, si existe. */
    static Fields of(JSONObject json) throws Unreadable {
        if (json == null) {
            throw new Unreadable();
        }
        return new Fields(json);
    }

    /** Falla si el objeto trae algún campo que no esté en `known`. */
    void only(String... known) throws Unreadable {
        List<String> expected = Arrays.asList(known);
        for (Iterator<String> keys = json.keys(); keys.hasNext(); ) {
            if (!expected.contains(keys.next())) {
                throw new Unreadable();
            }
        }
    }

    boolean has(String key) {
        return json.has(key);
    }

    /** Texto obligatorio; puede estar vacío. */
    String text(String key) throws Unreadable {
        Object value = json.opt(key);
        if (!(value instanceof String)) {
            throw new Unreadable();
        }
        return (String) value;
    }

    /** Texto obligatorio y no vacío: un código, una clase o una referencia. */
    String name(String key) throws Unreadable {
        String value = text(key);
        if (value.isEmpty()) {
            throw new Unreadable();
        }
        return value;
    }

    /** Entero obligatorio, sin decimales ni comillas. */
    int integer(String key) throws Unreadable {
        Object value = json.opt(key);
        if (!(value instanceof Integer)) {
            throw new Unreadable();
        }
        return (Integer) value;
    }

    /** Objeto obligatorio. */
    Fields object(String key) throws Unreadable {
        return of(json.optJSONObject(key));
    }

    /** Lista obligatoria. */
    JSONArray list(String key) throws Unreadable {
        JSONArray value = json.optJSONArray(key);
        if (value == null) {
            throw new Unreadable();
        }
        return value;
    }
}
