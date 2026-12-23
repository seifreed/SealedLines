package org.sealedlines.verify;

import android.view.View;
import android.widget.TextView;

/**
 * Escritura de rótulos que se pintan muchas veces con el mismo estado. Un
 * rótulo que es región viva se anuncia cada vez que se le escribe, aunque el
 * texto sea el mismo: aquí solo se escribe lo que cambia.
 */
final class Labels {
    private Labels() {}

    /** Deja el rótulo con ese texto y a la vista, u oculto y vacío si es `null`. */
    static void set(TextView label, CharSequence text) {
        CharSequence wanted = text == null ? "" : text;
        if (!label.getText().toString().contentEquals(wanted)) {
            label.setText(wanted);
        }
        show(label, text != null);
    }

    /** Deja el rótulo con el texto de ese recurso, u oculto y vacío si es 0. */
    static void set(TextView label, int resource) {
        set(label, resource == 0 ? null : label.getResources().getText(resource));
    }

    static void show(View view, boolean visible) {
        int wanted = visible ? View.VISIBLE : View.GONE;
        if (view.getVisibility() != wanted) {
            view.setVisibility(wanted);
        }
    }
}
