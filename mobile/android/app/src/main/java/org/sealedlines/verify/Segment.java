package org.sealedlines.verify;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.regex.Pattern;
import org.json.JSONArray;

/**
 * Trozo de un texto revelado, como lo entrega el núcleo: texto que se ve tal
 * cual o el código de un carácter señalado, que no se ve o que cambia el orden
 * de lectura. El carácter señalado no llega nunca a esta aplicación; solo su
 * código. Inmutable.
 */
final class Segment {
    /** Código de un carácter señalado, como `U+202E`. */
    private static final Pattern CODE = Pattern.compile("U\\+[0-9A-F]{4,6}");

    /** Texto que se ve tal cual; `null` si el trozo es un carácter señalado. */
    final String text;
    /** Código del carácter señalado; `null` si el trozo es texto. */
    final String code;

    private Segment(String text, String code) {
        this.text = text;
        this.code = code;
    }

    /** El trozo nombra un carácter señalado en lugar de traer texto. */
    boolean marked() {
        return code != null;
    }

    /**
     * Los trozos de un texto, en orden; ninguno si el texto está vacío. Cada
     * uno trae exactamente una de las dos claves. Un trozo de texto vacío o con
     * un carácter que el núcleo debía haber señalado no se entiende: pintarlo
     * enseñaría un mensaje distinto del que se lee.
     */
    static List<Segment> read(JSONArray array) throws Fields.Unreadable {
        List<Segment> segments = new ArrayList<>();
        for (int i = 0; i < array.length(); i++) {
            Fields segment = Fields.of(array.optJSONObject(i));
            segment.only("text", "code");
            if (segment.has("text") == segment.has("code")) {
                throw new Fields.Unreadable();
            }
            segments.add(segment.has("code") ? code(segment) : text(segment));
        }
        return Collections.unmodifiableList(segments);
    }

    private static Segment code(Fields segment) throws Fields.Unreadable {
        String code = segment.text("code");
        if (!CODE.matcher(code).matches()) {
            throw new Fields.Unreadable();
        }
        return new Segment(null, code);
    }

    private static Segment text(Fields segment) throws Fields.Unreadable {
        String text = segment.name("text");
        for (int i = 0; i < text.length(); i++) {
            if (mustBeMarked(text.charAt(i))) {
                throw new Fields.Unreadable();
            }
        }
        return new Segment(text, null);
    }

    /**
     * El mismo conjunto que señala el núcleo (`contracts/shown-text.json`):
     * controles salvo el salto de línea y el tabulador, la marca árabe,
     * espacios de ancho cero, marcas, inversiones y aislantes de dirección,
     * separadores de línea Unicode, operadores invisibles y la marca de orden
     * de bytes. Todos caben en un `char`.
     */
    static boolean mustBeMarked(char character) {
        if (character == '\n' || character == '\t') {
            return false;
        }
        return Character.getType(character) == Character.CONTROL
                || character == '\u061c'
                || (character >= '\u200b' && character <= '\u200f')
                || (character >= '\u2028' && character <= '\u202e')
                || (character >= '\u2060' && character <= '\u2069')
                || character == '\ufeff';
    }
}
