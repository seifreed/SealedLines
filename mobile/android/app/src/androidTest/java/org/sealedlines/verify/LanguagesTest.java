package org.sealedlines.verify;

import static org.junit.Assert.assertEquals;

import android.content.Context;
import android.content.res.Configuration;
import android.os.LocaleList;
import androidx.test.platform.app.InstrumentationRegistry;
import org.junit.Test;

/**
 * Qué textos elige Android para cada idioma del sistema: los siete de la
 * aplicación, sus variantes regionales y un idioma que no tiene.
 */
public class LanguagesTest {
    private final Context context = InstrumentationRegistry.getInstrumentation().getTargetContext();

    /** «Abrir un archivo» tal como lo vería un sistema con esos idiomas. */
    private String openFile(String languageTags) {
        Configuration configuration = new Configuration(context.getResources().getConfiguration());
        configuration.setLocales(LocaleList.forLanguageTags(languageTags));
        return context.createConfigurationContext(configuration).getString(R.string.open_file);
    }

    @Test
    public void spanishIsTheReferenceLanguage() {
        assertEquals("Abrir un archivo", openFile("es-ES"));
        assertEquals("Abrir un archivo", openFile("es-MX"));
    }

    @Test
    public void languageWithoutTranslationFallsBackToSpanish() {
        assertEquals("Abrir un archivo", openFile("fr-FR"));
    }

    @Test
    public void english() {
        assertEquals("Open a file", openFile("en-US"));
        assertEquals("Open a file", openFile("en-GB"));
    }

    @Test
    public void catalanAndValencianAreDifferent() {
        assertEquals("Obre un fitxer", openFile("ca"));
        assertEquals("Obre un fitxer", openFile("ca-ES"));
        assertEquals("Obre un fitxer", openFile("ca-AD"));
        assertEquals("Obre un fitxer", openFile("ca-FR"));
        assertEquals("Obre un fitxer", openFile("ca-IT"));
        assertEquals("Obri un fitxer", openFile("ca-ES-valencia"));
        assertEquals("Obri un fitxer", openFile("ca-valencia"));
    }

    @Test
    public void basque() {
        assertEquals("Fitxategi bat ireki", openFile("eu-ES"));
    }

    @Test
    public void galician() {
        assertEquals("Abrir un ficheiro", openFile("gl-ES"));
    }

    @Test
    public void araneseIsOfferedToEveryOccitanSetting() {
        assertEquals("Daurir un fichèr", openFile("oc-ES"));
        assertEquals("Daurir un fichèr", openFile("oc-ES-aranes"));
        assertEquals("Daurir un fichèr", openFile("oc-FR"));
        assertEquals("Daurir un fichèr", openFile("oc"));
    }

    @Test
    public void secondPreferredLanguageIsUsedWhenTheFirstHasNoTranslation() {
        assertEquals("Fitxategi bat ireki", openFile("fr-FR,eu-ES"));
        assertEquals("Open a file", openFile("fr-FR,en-US"));
    }

    /** Sin `values-es`, Android saltaría al segundo idioma antes que a `values`. */
    @Test
    public void spanishIsNotSkippedWhenAnotherLanguageFollows() {
        assertEquals("Abrir un archivo", openFile("es-ES,en-US"));
        assertEquals("Abrir un archivo", openFile("es-ES,ca-ES"));
        assertEquals("Abrir un archivo", openFile("es-US,en-US"));
    }

    @Test
    public void firstPreferredLanguageWinsOverSpanish() {
        assertEquals("Obre un fitxer", openFile("ca-ES,es-ES"));
        assertEquals("Obri un fitxer", openFile("ca-ES-valencia,es-ES"));
        assertEquals("Daurir un fichèr", openFile("oc-ES,ca-ES,es-ES"));
    }

    @Test
    public void countsFollowTheLanguage() {
        Configuration configuration = new Configuration(context.getResources().getConfiguration());
        configuration.setLocales(LocaleList.forLanguageTags("eu-ES"));
        Context basque = context.createConfigurationContext(configuration);

        assertEquals(
                "mezu 1 agerian",
                basque.getResources().getQuantityString(R.plurals.lines_summary_revealed, 1, 1));
        assertEquals(
                "15 posizio pribatu",
                basque.getResources().getQuantityString(R.plurals.lines_summary_private, 15, 15));
    }
}
