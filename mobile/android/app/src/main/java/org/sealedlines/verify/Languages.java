package org.sealedlines.verify;

import java.util.Locale;

/**
 * Idiomas de la aplicación, los mismos que en el escritorio: castellano,
 * inglés, catalán, valenciano, euskera, gallego y aranés. Cada uno tiene su
 * carpeta `res/values-…`.
 */
final class Languages {
    /**
     * Etiquetas BCP 47 en el orden del selector. La primera, vacía, es «el del
     * sistema». El aranés se ofrece a cualquier configuración en occitano.
     */
    private static final String[] TAGS = {
        "", "es", "en", "ca", "ca-ES-valencia", "eu", "gl", "oc"
    };

    private Languages() {}

    static int count() {
        return TAGS.length;
    }

    /** Etiqueta del idioma en esa posición del selector; vacía para el del sistema. */
    static String tag(int position) {
        return TAGS[position];
    }

    /** Los idiomas que se pueden elegir, separados por comas. */
    static String offered() {
        return String.join(",", TAGS).substring(1);
    }

    /**
     * Posición del selector que corresponde a la etiqueta elegida para la
     * aplicación. Vacía o de un idioma que no tenemos: la del sistema.
     */
    static int position(String chosen) {
        String[] subtags = chosen.toLowerCase(Locale.ROOT).split("-");
        String language = subtags[0];
        if (language.equals("ca") && has(subtags, "valencia")) {
            language = "ca-es-valencia";
        }
        for (int position = 1; position < TAGS.length; position++) {
            if (TAGS[position].toLowerCase(Locale.ROOT).equals(language)) {
                return position;
            }
        }
        return 0;
    }

    private static boolean has(String[] subtags, String wanted) {
        for (String subtag : subtags) {
            if (subtag.equals(wanted)) {
                return true;
            }
        }
        return false;
    }
}
