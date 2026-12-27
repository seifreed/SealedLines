package org.sealedlines.verify;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Idiomas de la aplicación, los mismos que en el escritorio: castellano,
 * inglés, catalán, valenciano, euskera, gallego y aranés. Cada uno tiene su
 * carpeta `res/values-…`.
 */
final class Languages {
    /**
     * Idiomas en el orden del selector: la etiqueta BCP 47 de cada uno junto
     * al recurso de su nombre, escrito en ese mismo idioma. El primero, de
     * etiqueta vacía, es «el del sistema». El aranés se ofrece a cualquier
     * configuración en occitano.
     */
    private static final Language[] OFFERED = {
        new Language("", R.string.language_system),
        new Language("es", R.string.language_es),
        new Language("en", R.string.language_en),
        new Language("ca", R.string.language_ca),
        new Language("ca-ES-valencia", R.string.language_valencia),
        new Language("eu", R.string.language_eu),
        new Language("gl", R.string.language_gl),
        new Language("oc", R.string.language_aranes),
    };

    /** Un idioma del selector: su etiqueta y el recurso de su nombre. */
    private static final class Language {
        final String tag;
        final int name;

        Language(String tag, int name) {
            this.tag = tag;
            this.name = name;
        }
    }

    private Languages() {}

    static int count() {
        return OFFERED.length;
    }

    /** Etiqueta del idioma en esa posición del selector; vacía para el del sistema. */
    static String tag(int position) {
        return OFFERED[position].tag;
    }

    /** Recurso del nombre que el selector muestra en esa posición. */
    static int name(int position) {
        return OFFERED[position].name;
    }

    /** Los idiomas que se pueden elegir, separados por comas. */
    static String offered() {
        List<String> tags = new ArrayList<>();
        for (int position = 1; position < OFFERED.length; position++) {
            tags.add(OFFERED[position].tag);
        }
        return String.join(",", tags);
    }

    /**
     * Posición del selector que corresponde a la etiqueta elegida para la
     * aplicación. Vacía o de un idioma que no tenemos: la del sistema. Si es
     * una lista de etiquetas separadas por comas, cuenta la primera, que es
     * la que Android prefiere: las demás no añaden ni quitan nada.
     */
    static int position(String chosen) {
        String first = chosen.replaceFirst(",.*", "");
        String[] subtags = first.toLowerCase(Locale.ROOT).split("-");
        String language = subtags[0];
        if (language.equals("ca") && has(subtags, "valencia")) {
            language = "ca-es-valencia";
        }
        for (int position = 1; position < OFFERED.length; position++) {
            if (OFFERED[position].tag.toLowerCase(Locale.ROOT).equals(language)) {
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
