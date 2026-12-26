package org.sealedlines.verify;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.regex.Pattern;
import org.json.JSONArray;

/**
 * Trozo de un texto revelado, como lo entrega el núcleo: texto que se ve tal
 * cual o el código de un carácter señalado. Se señalan los caracteres de la
 * lista cerrada de `contracts/shown-text.json` (controles, separadores de
 * línea, controles de dirección y lo que Unicode manda no pintar, incluidas
 * las etiquetas); no «todo lo que no se ve»: los espacios y los selectores de
 * presentación U+FE0E y U+FE0F llegan dentro del texto (decisión 0038). El
 * carácter señalado no llega nunca a esta aplicación; solo su código.
 * Inmutable.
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
        if (hasMarked(text)) {
            throw new Fields.Unreadable();
        }
        return new Segment(text, null);
    }

    /** El texto trae algún carácter que el núcleo señala. */
    private static boolean hasMarked(String text) {
        return text.codePoints().anyMatch(Segment::mustBeMarked);
    }

    /**
     * El mismo conjunto que señala el núcleo (`contracts/shown-text.json`),
     * por punto de código, porque parte de él no cabe en un `char`: controles
     * salvo el salto de línea y el tabulador, los separadores de línea y de
     * párrafo, la anotación interlineal y todo punto que Unicode manda no
     * pintar (guion opcional, unión de grafemas, marca árabe, rellenos de
     * hangul, vocales jemeres inherentes, selectores y separador mongoles,
     * espacios de ancho cero, marcas, inversiones y aislantes de dirección,
     * operadores invisibles, controles en desuso, selectores de variación,
     * marca de orden de bytes, controles de taquigrafía y de notación musical
     * y el bloque de etiquetas). Quedan fuera a sabiendas U+FE0E y U+FE0F. Los
     * rangos van escritos uno a uno para no depender de las tablas de Unicode
     * del dispositivo, con una excepción: los controles se preguntan a
     * `Character.getType`, porque la categoría Cc (U+0000 a U+001F y U+007F a
     * U+009F) está cerrada por la política de estabilidad de Unicode y es la
     * misma en toda versión de Android (decisión 0038). Un sustituto suelto no
     * es un carácter y no se señala.
     */
    private static boolean mustBeMarked(int point) {
        if (point == '\n' || point == '\t') {
            return false;
        }
        return Character.getType(point) == Character.CONTROL
                || point == 0x00ad
                || point == 0x034f
                || point == 0x061c
                || within(point, 0x115f, 0x1160)
                || within(point, 0x17b4, 0x17b5)
                || within(point, 0x180b, 0x180f)
                || within(point, 0x200b, 0x200f)
                || within(point, 0x2028, 0x202e)
                || within(point, 0x2060, 0x206f)
                || point == 0x3164
                || within(point, 0xfe00, 0xfe0d)
                || point == 0xfeff
                || point == 0xffa0
                || within(point, 0xfff0, 0xfffb)
                || within(point, 0x1bca0, 0x1bca3)
                || within(point, 0x1d173, 0x1d17a)
                || within(point, 0xe0000, 0xe0fff);
    }

    private static boolean within(int point, int first, int last) {
        return point >= first && point <= last;
    }
}
