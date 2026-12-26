package org.sealedlines.verify;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import org.junit.jupiter.api.Test;

/**
 * El texto revelado tal como se pinta, con los casos que comparten todos los
 * verificadores (`contracts/shown-text.json`): el núcleo los parte en esos
 * trozos; aquí se afirma que la aplicación los lee y que lo que pinta no trae
 * ningún carácter señalado.
 */
class ShownTest {
    private static final JSONObject SHARED = shared();

    private static JSONObject shared() {
        try (InputStream input = ShownTest.class.getResourceAsStream("/shown-text.json")) {
            if (input == null) {
                throw new IllegalStateException("Falta contracts/shown-text.json");
            }
            return new JSONObject(new String(input.readAllBytes(), StandardCharsets.UTF_8));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    private static Shown shown(List<Segment> segments) {
        return Shown.of(segments, code -> "<" + code + ">");
    }

    /**
     * El texto trae algún carácter señalado: la aplicación no lo lee como un
     * trozo de texto. Es la única entrada que tiene la regla, y por ella se
     * prueba.
     */
    private static boolean hasMarked(String text) {
        if (text.isEmpty()) {
            return false;
        }
        try {
            Segment.read(new JSONArray().put(new JSONObject().put("text", text)));
            return false;
        } catch (Fields.Unreadable e) {
            return true;
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    private static boolean mustBeMarked(int code) {
        return hasMarked(new String(Character.toChars(code)));
    }

    /** Rango «U+0000-U+0008» o un solo código «U+061C» del contrato. */
    private static int[] range(String written) {
        String[] ends = written.split("-");
        int first = Integer.parseInt(ends[0].substring(2), 16);
        int last = Integer.parseInt(ends[ends.length - 1].substring(2), 16);
        return new int[] {first, last};
    }

    @Test
    void markedSetIsExactlyTheOneOfTheSharedContract() throws JSONException {
        boolean[] expected = new boolean[Character.MAX_CODE_POINT + 1];
        JSONArray marked = SHARED.getJSONArray("marked");
        for (int i = 0; i < marked.length(); i++) {
            int[] range = range(marked.getString(i));
            for (int code = range[0]; code <= range[1]; code++) {
                expected[code] = true;
            }
        }

        assertTrue(marked.length() > 0);
        for (int code = 0; code <= Character.MAX_CODE_POINT; code++) {
            boolean refused = mustBeMarked(code);
            if (expected[code] != refused) {
                assertEquals(expected[code], refused, String.format("U+%04X", code));
            }
        }
    }

    /** Lo que se deja pasar a sabiendas está escrito en el contrato. */
    @Test
    void presentationSelectorsAreLeftUnmarkedOnPurpose() throws JSONException {
        JSONArray unmarked = SHARED.getJSONObject("unmarked").getJSONArray("codes");

        assertEquals(2, unmarked.length());
        for (int i = 0; i < unmarked.length(); i++) {
            assertFalse(mustBeMarked(range(unmarked.getString(i))[0]));
        }
        assertFalse(mustBeMarked(0xfe0e));
        assertFalse(mustBeMarked(0xfe0f));
    }

    /** Un carácter de fuera del plano básico se señala entero, no por mitades. */
    @Test
    void textWithAHiddenTagIsNotReadAsPlainText() throws JSONException {
        String hidden = "ok" + new String(Character.toChars(0xe0068));
        JSONArray raw = new JSONArray().put(new JSONObject().put("text", hidden));

        assertTrue(hasMarked(hidden));
        assertThrows(Fields.Unreadable.class, () -> Segment.read(raw));
    }

    @Test
    void everySharedCaseIsReadAndPaintedWithoutItsMarkedCharacters()
            throws Fields.Unreadable, JSONException {
        JSONArray cases = SHARED.getJSONArray("cases");
        int withMarks = 0;
        for (int i = 0; i < cases.length(); i++) {
            JSONObject example = cases.getJSONObject(i);
            String name = example.getString("name");
            String original = example.getString("text");
            JSONArray written = example.getJSONArray("segments");

            Shown shown = shown(Segment.read(written));

            StringBuilder expected = new StringBuilder();
            int marks = 0;
            for (int j = 0; j < written.length(); j++) {
                JSONObject segment = written.getJSONObject(j);
                expected.append(segment.optString("text")).append(segment.optString("code"));
                marks += segment.has("code") ? 1 : 0;
            }
            assertEquals(expected.toString(), shown.text, name);
            assertEquals(marks, shown.marks(), name);
            assertFalse(hasMarked(shown.text), name);
            assertFalse(hasMarked(shown.spoken), name);
            assertEquals(marks > 0, hasMarked(original), name);
            for (int mark = 0; mark < shown.marks(); mark++) {
                String code = shown.text.substring(shown.start(mark), shown.end(mark));
                assertTrue(code.matches("U\\+[0-9A-F]{4,6}"), name);
            }
            withMarks += marks > 0 ? 1 : 0;
        }
        assertTrue(withMarks > 0, "El contrato no trae ningún carácter señalado");
    }

    /** Lo que el núcleo debía haber señalado no se pinta: no se entiende. */
    @Test
    void sharedTextWithMarkedCharactersIsNotReadAsOnePlainSegment() throws JSONException {
        JSONArray cases = SHARED.getJSONArray("cases");
        int refused = 0;
        for (int i = 0; i < cases.length(); i++) {
            JSONObject example = cases.getJSONObject(i);
            // Qué casos llevan un carácter señalado lo dice el contrato, no lo que se prueba.
            if (example.getJSONArray("segments").toString().contains("\"code\"")) {
                JSONArray raw =
                        new JSONArray().put(new JSONObject().put("text", example.getString("text")));

                assertThrows(
                        Fields.Unreadable.class,
                        () -> Segment.read(raw),
                        example.getString("name"));
                refused++;
            }
        }
        assertTrue(refused > 0, "El contrato no trae ningún carácter señalado");
    }

    @Test
    void codesAreLocatedInWhatIsPaintedAndNamedInWhatIsSpoken()
            throws Fields.Unreadable, JSONException {
        Shown shown =
                shown(
                        Segment.read(
                                new JSONArray(
                                        "[{\"text\":\"abc\"},{\"code\":\"U+202E\"},"
                                                + "{\"text\":\"dcba\"},{\"code\":\"U+200B\"}]")));

        assertEquals("abcU+202EdcbaU+200B", shown.text);
        assertEquals("abc<U+202E>dcba<U+200B>", shown.spoken);
        assertEquals(2, shown.marks());
        assertEquals(3, shown.start(0));
        assertEquals(9, shown.end(0));
        assertEquals(13, shown.start(1));
        assertEquals(19, shown.end(1));
    }

    @Test
    void textInsideALabelKeepsItsCodesInPlace() throws Fields.Unreadable, JSONException {
        Shown alias =
                shown(Segment.read(new JSONArray("[{\"text\":\"B\"},{\"code\":\"U+200B\"}]")));

        Shown label = alias.within("Posición 2 · ", " ·");

        assertEquals("Posición 2 · BU+200B ·", label.text);
        assertEquals("Posición 2 · B<U+200B> ·", label.spoken);
        assertEquals(1, label.marks());
        assertEquals("U+200B", label.text.substring(label.start(0), label.end(0)));
    }

    @Test
    void emptyTextIsPaintedEmpty() throws Fields.Unreadable, JSONException {
        Shown shown = shown(Segment.read(new JSONArray()));

        assertEquals("", shown.text);
        assertEquals("", shown.spoken);
        assertEquals(0, shown.marks());
    }
}
