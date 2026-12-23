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
        "eu-ES, eu",
        "gl-ES, gl",
        "oc-ES, oc",
        "oc-FR, oc",
        "oc-ES-aranes, oc",
    })
    void regionalSettingSelectsItsLanguage(String chosen, String expected) {
        assertEquals(expected, Languages.tag(Languages.position(chosen)));
    }

    @ParameterizedTest
    @ValueSource(strings = {"", "fr-FR", "de", "und"})
    void languageWeDoNotHaveIsTheSystemOne(String chosen) {
        assertEquals(0, Languages.position(chosen));
    }

    /** La lista del sistema puede traer varios: cuenta el primero. */
    @Test
    void firstLanguageOfAListCounts() {
        assertEquals("eu", Languages.tag(Languages.position("eu-ES,es-ES")));
    }
}
