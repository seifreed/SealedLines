package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;
import org.junit.jupiter.params.provider.ValueSource;

class LanguagesTest {
    @Test
    void sevenLanguagesAreOfferedBesidesTheSystemOne() {
        assertEquals(8, Languages.count());
        assertEquals("", Languages.tag(0));
        assertEquals("es,en,ca,ca-ES-valencia,eu,gl,oc", Languages.offered());
    }

    /** El selector pinta cada nombre en la posición de su etiqueta: un cruce elegiría otro idioma. */
    @Test
    void everyLanguageIsShownUnderItsOwnName() {
        assertEquals(R.string.language_system, Languages.name(Languages.position("")));
        assertEquals(R.string.language_es, Languages.name(Languages.position("es")));
        assertEquals(R.string.language_en, Languages.name(Languages.position("en")));
        assertEquals(R.string.language_ca, Languages.name(Languages.position("ca")));
        assertEquals(
                R.string.language_valencia, Languages.name(Languages.position("ca-ES-valencia")));
        assertEquals(R.string.language_eu, Languages.name(Languages.position("eu")));
        assertEquals(R.string.language_gl, Languages.name(Languages.position("gl")));
        assertEquals(R.string.language_aranes, Languages.name(Languages.position("oc")));
    }

    @Test
    void everyOfferedLanguageIsItsOwnChoice() {
        for (int position = 0; position < Languages.count(); position++) {
            assertEquals(position, Languages.position(Languages.tag(position)));
        }
    }

    @ParameterizedTest
    @CsvSource({
        "es-ES, es",
        "es-MX, es",
        "en-GB, en",
        "ca-ES, ca",
        "ca-AD, ca",
        "ca-ES-valencia, ca-ES-valencia",
        "ca-valencia, ca-ES-valencia",
        "CA-es-VALENCIA, ca-ES-valencia",
        "ca-valencia-u-nu-latn, ca-ES-valencia",
        "ca-ES-valencia-x-privat, ca-ES-valencia",
        "eu-ES, eu",
        "gl-ES, gl",
        "oc-ES, oc",
        "oc-FR, oc",
        "oc-ES-aranes, oc",
    })
    void regionalSettingSelectsItsLanguage(String chosen, String expected) {
        // Los dos casos con extensión o uso privado detrás: la variante cuenta
        // en cualquier posición, no solo como última subetiqueta.
        assertEquals(expected, Languages.tag(Languages.position(chosen)));
    }

    /**
     * «valencia» es una variante del catalán: en otro idioma no elige el
     * valenciano, y suelta no es ningún idioma.
     */
    @Test
    void valenciaOnlyCountsAsAVariantOfCatalan() {
        assertEquals("es", Languages.tag(Languages.position("es-valencia")));
        assertEquals("oc", Languages.tag(Languages.position("oc-ES-valencia")));
        assertEquals(0, Languages.position("valencia"));
        assertEquals(0, Languages.position("fr-valencia"));
        assertEquals("ca", Languages.tag(Languages.position("ca-ES-valenciana")));
    }

    @ParameterizedTest
    @ValueSource(strings = {"", "fr-FR", "de", "und"})
    void languageWeDoNotHaveIsTheSystemOne(String chosen) {
        assertEquals(0, Languages.position(chosen));
    }

    /**
     * Auditoría 16, A16-N4: la elección puede ser una lista de etiquetas
     * separadas por comas, y cuenta la primera entera. Ni la región ni la
     * variante de las siguientes se le pegan, y la primera cuenta aunque no
     * lleve región.
     */
    @ParameterizedTest
    @CsvSource(
            delimiter = '|',
            value = {
                "eu-ES,es-ES | eu",
                "eu,es | eu",
                "es,eu | es",
                "ca-ES-valencia,es-ES | ca-ES-valencia",
                "ca-ES,ca-ES-valencia | ca",
                "ca,ca-ES-valencia | ca",
                "ca-valencia,ca | ca-ES-valencia",
                "es-ES,ca-ES-valencia | es",
                "oc,ca-valencia,es | oc",
                "gl-ES,en-GB | gl",
                "EN-gb,ES | en",
                "ca-ES-valencia, | ca-ES-valencia",
            })
    void onlyTheFirstLanguageOfAListCounts(String chosen, String expected) {
        assertEquals(expected, Languages.tag(Languages.position(chosen)));
    }

    /** Una lista cuyo primer idioma no tenemos es «el del sistema», aunque tengamos los demás. */
    @ParameterizedTest
    @ValueSource(strings = {"fr-FR,es-ES", "de,ca-ES-valencia", ",es", ",", "fr,valencia", "valencia,ca"})
    void listThatStartsWithALanguageWeDoNotHaveIsTheSystemOne(String chosen) {
        assertEquals(0, Languages.position(chosen));
    }
}
