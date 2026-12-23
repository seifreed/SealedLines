package org.sealedlines.verify;

import android.app.Activity;
import android.app.LocaleManager;
import android.os.Build;
import android.os.LocaleList;
import android.view.View;
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.Spinner;

/**
 * Selector de idioma del inicio. El valenciano y el aranés no están entre los
 * idiomas que ofrecen los ajustes de Android, así que se eligen aquí. La
 * elección la guarda el sistema (idioma por aplicación, desde Android 13), no
 * la aplicación; en versiones anteriores el selector no aparece y se sigue el
 * idioma del sistema.
 */
final class LanguageMenu implements AdapterView.OnItemSelectedListener {
    /** Nombre de cada idioma en ese mismo idioma, en el orden de {@link Languages}. */
    private static final int[] NAMES = {
        R.string.language_system,
        R.string.language_es,
        R.string.language_en,
        R.string.language_ca,
        R.string.language_valencia,
        R.string.language_eu,
        R.string.language_gl,
        R.string.language_aranes,
    };

    private final Activity activity;

    LanguageMenu(Activity activity) {
        this.activity = activity;
    }

    /** Muestra el selector con el idioma elegido, o lo oculta si no se puede elegir. */
    void attach() {
        Spinner spinner = activity.findViewById(R.id.language);
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            spinner.setVisibility(View.GONE);
            activity.findViewById(R.id.language_label).setVisibility(View.GONE);
            return;
        }
        String[] names = new String[Languages.count()];
        for (int position = 0; position < names.length; position++) {
            names[position] = activity.getString(NAMES[position]);
        }
        ArrayAdapter<String> adapter =
                new ArrayAdapter<>(activity, android.R.layout.simple_spinner_item, names);
        adapter.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        spinner.setAdapter(adapter);
        spinner.setSelection(Languages.position(chosen()));
        spinner.setOnItemSelectedListener(this);
    }

    /** Etiqueta del idioma elegido para la aplicación; vacía si es el del sistema. */
    private String chosen() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            return "";
        }
        return activity.getSystemService(LocaleManager.class).getApplicationLocales().toLanguageTags();
    }

    @Override
    public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
        // También se llama al pintar el selector: solo cuenta un cambio.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU
                || position == Languages.position(chosen())) {
            return;
        }
        activity.getSystemService(LocaleManager.class)
                .setApplicationLocales(LocaleList.forLanguageTags(Languages.tag(position)));
    }

    @Override
    public void onNothingSelected(AdapterView<?> parent) {}
}
