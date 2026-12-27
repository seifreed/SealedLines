// Lo que dice el núcleo llega como clave con datos y se escribe con el
// catálogo del idioma activo. Aquí se recorre cada clave de la prueba dorada
// en los siete idiomas: ninguna se queda sin texto, sin un dato o a medio
// rellenar. Que cada idioma la traduzca, y no copie el castellano, lo exige
// la prueba de paridad con su lista de coincidencias justificadas.
import { NOTICES, REFUSALS, REJECTIONS, WARNINGS } from "../test/coreMessages";
import { CATALOGS, LOCALES, messagesFor } from "../i18n/catalog";
import { formatFor } from "../i18n/format";
import { REFERENCE, coreTextFor } from "./coreText";

const coreIn = (locale: (typeof LOCALES)[number]) =>
  coreTextFor(messagesFor(locale), formatFor(locale));

/** Cifras de un texto, sin separadores de millares. */
const digits = (text: string) => text.replace(/[\s.,]/g, "");

it("núcleo: en castellano cada dato se escribe en su sitio y con su forma", () => {
  const core = coreIn("es");
  expect(core.notice({ key: "grant_verified", args: { position: 7 } })).toBe(
    "El mensaje 07 coincide con el recibo inicial",
  );
  expect(
    core.refusal({
      key: "phrase_policy",
      args: { min_chars: 15, max_bytes: 512 },
    }),
  ).toBe("Revisa la frase y su confirmación (15 caracteres a 512 bytes)");
  expect(
    core.refusal({ key: "import_count", args: { max_records: 50_000 } }),
  ).toBe("El archivo tiene más de 50 000 registros");
  expect(
    core.refusal({ key: "import_size", args: { max_mebibytes: 10 } }),
  ).toBe(
    "El archivo supera el tamaño máximo de 10 MiB. No se ha leído una parte",
  );
  expect(
    core.refusal({ key: "import_range", args: { max_messages: 256 } }),
  ).toBe("Elige un tramo continuo de 1 a 256 mensajes dentro del archivo");
  // Una cantidad no es una posición: ni se rellena a dos cifras ni pierde los
  // millares.
  expect(
    core.refusal({
      key: "phrase_policy",
      args: { min_chars: 8, max_bytes: 4096 },
    }),
  ).toBe("Revisa la frase y su confirmación (8 caracteres a 4 096 bytes)");
  expect(
    core.refusal({ key: "import_size", args: { max_mebibytes: 5 } }),
  ).toContain("máximo de 5 MiB");
  expect(core.refusal({ key: "import_range", args: { max_messages: 9 } })).toBe(
    "Elige un tramo continuo de 1 a 9 mensajes dentro del archivo",
  );
  expect(
    core.refusal({ key: "import_participants", args: { max_participants: 6 } }),
  ).toContain("más de 6 participantes");
  expect(core.refusal({ key: "import_count", args: { max_records: 9 } })).toBe(
    "El archivo tiene más de 9 registros",
  );
  expect(core.refusal({ key: "no_mode" })).toBe("Elige un modo");
  expect(core.rejection({ key: "controller_poisoned" })).toBe(
    "Reinicia la aplicación",
  );
  expect(core.warning("edited")).toBe(CATALOGS.es.core.warnings.edited);
  expect(core.receipt("abc123")).toBe("Recibo abc123…");
});

it("núcleo: el catálogo de referencia es el que comprueba el compilador", () => {
  expect(REFERENCE).toBe(CATALOGS.es.core);
});

it.each(LOCALES)(
  "núcleo: en «%s» cada clave tiene su texto, con todos sus datos y ningún hueco",
  (locale) => {
    const core = coreIn(locale);
    const written = [
      ...NOTICES.map((notice) => [notice, core.notice(notice)] as const),
      ...REFUSALS.map((refusal) => [refusal, core.refusal(refusal)] as const),
    ];
    for (const [message, text] of written) {
      expect(text.trim(), message.key).not.toBe("");
      expect(text, message.key).not.toMatch(/[{}]/);
      const args = "args" in message ? Object.values(message.args) : [];
      for (const value of args)
        expect(digits(text), message.key).toContain(String(value));
    }
    for (const rejection of REJECTIONS)
      expect(core.rejection(rejection).trim()).not.toBe("");
    for (const warning of WARNINGS)
      expect(core.warning(warning).trim()).not.toBe("");
    expect(core.receipt("abc123")).toContain("abc123");
    // Una posición se escribe siempre con dos cifras.
    expect(
      core.notice({ key: "demo_granted", args: { position: 7 } }),
    ).toContain("07");
  },
);

it("núcleo: dos claves distintas nunca comparten texto dentro de su grupo", () => {
  for (const locale of LOCALES) {
    const core = coreIn(locale);
    const notices = NOTICES.map(core.notice);
    const refusals = REFUSALS.map(core.refusal);
    expect(new Set(notices).size, locale).toBe(notices.length);
    expect(new Set(refusals).size, locale).toBe(refusals.length);
  }
});
