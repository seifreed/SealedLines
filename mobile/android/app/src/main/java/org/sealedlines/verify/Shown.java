package org.sealedlines.verify;

import java.util.Arrays;
import java.util.List;
import java.util.function.UnaryOperator;

/**
 * Un texto revelado tal como se pinta: los trozos seguidos, con cada carácter
 * señalado escrito por su código, y dónde cae cada código para resaltarlo. Es
 * lo único que llega a una vista, así que lo que se selecciona o se copia
 * tampoco puede traer el carácter. Inmutable.
 */
final class Shown {
    /** Lo que se pinta. */
    final String text;
    /** Lo mismo con cada código dicho con palabras, para quien no lo ve. */
    final String spoken;
    /** Inicio y fin de cada código en {@link #text}, por parejas. */
    private final int[] marks;

    private Shown(String text, String spoken, int[] marks) {
        this.text = text;
        this.spoken = spoken;
        this.marks = marks;
    }

    /**
     * @param named cómo se dice un carácter señalado a partir de su código
     */
    static Shown of(List<Segment> segments, UnaryOperator<String> named) {
        StringBuilder text = new StringBuilder();
        StringBuilder spoken = new StringBuilder();
        int[] marks = new int[2 * segments.size()];
        int count = 0;
        for (Segment segment : segments) {
            if (segment.marked()) {
                marks[count++] = text.length();
                text.append(segment.code);
                marks[count++] = text.length();
                spoken.append(named.apply(segment.code));
            } else {
                text.append(segment.text);
                spoken.append(segment.text);
            }
        }
        return new Shown(text.toString(), spoken.toString(), Arrays.copyOf(marks, count));
    }

    /** El mismo texto dentro de un rótulo, entre `before` y `after`. */
    Shown within(String before, String after) {
        int[] moved = new int[marks.length];
        for (int i = 0; i < marks.length; i++) {
            moved[i] = marks[i] + before.length();
        }
        return new Shown(before + text + after, before + spoken + after, moved);
    }

    /** Caracteres señalados que trae el texto. */
    int marks() {
        return marks.length / 2;
    }

    /** Dónde empieza en {@link #text} el código del carácter señalado `index`. */
    int start(int index) {
        return marks[2 * index];
    }

    /** Dónde termina, sin incluirlo. */
    int end(int index) {
        return marks[2 * index + 1];
    }
}
