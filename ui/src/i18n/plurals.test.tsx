// Textos que dependen de un número o de un estado del núcleo: los decide el
// catálogo con las reglas del idioma, no una «s» fija ni un texto del núcleo.
import { render, screen } from "@testing-library/react";
import type { Comparison, RequestState } from "../ipc/types";
import {
  caseOf,
  hidden,
  openView,
  previewOf,
  revealed,
  show,
} from "../test/harness";
import { LOCALES, messagesFor, type Locale } from "./catalog";
import { es } from "./es";
import { fill, formatFor } from "./format";
import { listFor } from "./list";
import { numbersFor } from "./number";
import { Rich } from "./Rich";
import { hasIntlData, pluralFor } from "./plural";

const t = messagesFor("es");
const format = formatFor("es");

it("plurales: un solo mensaje, registro o posición se dice en singular", () => {
  const draft = (chosen: number, total: number) =>
    format.plural(t.draft.count, total, { chosen: String(chosen) });
  expect(draft(1, 1)).toBe("Vas a compartir 1 de 1 mensaje.");
  expect(draft(1, 3)).toBe("Vas a compartir 1 de 3 mensajes.");
  expect(draft(0, 0)).toBe("Vas a compartir 0 de 0 mensajes.");
  const authorized = (total: number) =>
    format.plural(t.caseFile.authorized.count, total, { authorized: "1" });
  expect(authorized(1)).toBe(
    "1 de 1 posición. La escritura local no confirma recepción.",
  );
  expect(authorized(2)).toBe(
    "1 de 2 posiciones. La escritura local no confirma recepción.",
  );
  const summary = (total: number) =>
    format.plural(t.review.summary, total, { source: "Telegram Desktop" });
  expect(summary(1)).toMatch(/^1 registro · /);
  expect(summary(250)).toMatch(/^250 registros · /);
});

it("plurales: las posiciones se enumeran como pide el idioma y el artículo concuerda", () => {
  const { title, summary } = t.preview;
  expect(format.list(["02"])).toBe("02");
  expect(format.list(["02", "03"])).toBe("02 y 03");
  expect(format.list(["02", "03", "04"])).toBe("02, 03 y 04");
  expect(format.plural(title.grant, 1, { positions: "02" })).toBe(
    "Compartir solo el 02",
  );
  expect(format.plural(title.grant, 2, { positions: "02 y 03" })).toBe(
    "Compartir solo los 02 y 03",
  );
  expect(format.plural(summary.plain, 1, { positions: "02" })).toBe(
    "Posición: 02.",
  );
  expect(format.plural(summary.plain, 2, { positions: "02 y 03" })).toBe(
    "Posiciones: 02 y 03.",
  );
  // Sin rellenar, para quien pone nodos en los huecos.
  expect(format.form(summary.labelled, 1)).toContain("Posición: {positions}.");
  expect(format.form(summary.labelled, 2)).toContain(
    "Posiciones: {positions}.",
  );
  // Otro idioma enumera a su manera con la misma función.
  expect(formatFor("en").list(["02", "03", "04"])).toBe("02, 03, and 04");
});

it("composición: un hueco sin dato se deja como está y el dato se escribe tal cual", () => {
  expect(fill("{a} y {b}", { a: "7" })).toBe("7 y {b}");
  expect(fill("sin huecos", {})).toBe("sin huecos");
  expect(format.integer(50_000)).toBe("50 000");
  expect(formatFor("en").integer(50_000)).toBe("50,000");
  expect(formatFor("ca").integer(50_000)).toBe("50.000");
  expect(format.mebibytes(10_485_760)).toBe("10");
  // Un decimal como mucho: 2,75 MiB se redondea, no se alarga.
  expect(format.mebibytes(2.75 * 1024 * 1024)).toBe("2,8");
  expect(format.hundredths(5)).toBe("0,05");
  // Siempre dos decimales, también cuando sobran ceros.
  expect(format.hundredths(5000)).toBe("50,00");
  expect(format.hundredths(6650)).toBe("66,50");
  // Cada idioma separa los millares como piden sus normas, no como `Intl`.
  expect(formatFor("ca-valencia").integer(50_000)).toBe("50.000");
  expect(formatFor("eu").integer(50_000)).toBe("50.000");
  expect(formatFor("gl").integer(50_000)).toBe("50 000");
  expect(formatFor("gl").integer(1_234_567)).toBe("1 234 567");
});

it("composición: la cantidad de un plural se escribe con los millares del idioma", () => {
  const summary = (locale: "es" | "en" | "eu") =>
    formatFor(locale).plural(messagesFor(locale).review.summary, 50_000, {
      source: "",
    });
  expect(summary("es")).toMatch(/^50 000 registros/);
  expect(summary("en")).toMatch(/^50,000 records/);
  expect(summary("eu")).toMatch(/^50\.000 /);
});

/** Lo que cada idioma dice que contiene un único código: verbo en singular. */
const SINGLE_CODE: Record<Locale, string> = {
  es: "Contiene los mismos 913 bytes que el archivo de intercambio.",
  en: "It contains the same 913 bytes as the exchange file.",
  ca: "Conté els mateixos 913 bytes que el fitxer d'intercanvi.",
  "ca-valencia": "Conté els mateixos 913 bytes que el fitxer d'intercanvi.",
  eu: "Truke-fitxategiaren 913 byte berberak ditu.",
  gl: "Contén os mesmos 913 bytes ca o ficheiro de intercambio.",
  "oc-aranes": "Que contie es madeishi 913 bytes qu'eth fichèr d'escambi.",
};

it.each(LOCALES)(
  "plurales: «%s» dice de un único código lo que contiene en singular",
  (locale) => {
    const t = messagesFor(locale).codes.instructions;
    const format = formatFor(locale);
    // La última frase habla del código o de los códigos: con uno solo, el
    // verbo no puede ser el del plural.
    const last = (count: number) =>
      format.plural(t, count, { bytes: "913" }).split(". ").at(-1);
    expect(last(1)).toBe(SINGLE_CODE[locale]);
    expect(last(5)).not.toBe(last(1));
  },
);

it("plurales: la revisión de una ampliación de varias posiciones concuerda en pantalla", async () => {
  await show(
    openView(
      {
        type: "preview",
        preview: previewOf({ purpose: "grant", positions: [2, 3] }),
      },
      "source",
    ),
  );
  screen.getByRole("heading", { level: 1, name: "Compartir solo los 02 y 03" });
  const summary = screen.getByText("Destino ficticio").closest("p");
  expect(summary?.textContent).toBe(
    "Destinatario previsto según tu etiqueta: Destino ficticio. Posiciones: 02 y 03.",
  );
});

it("estados: el catálogo nombra cada estado que da el núcleo", async () => {
  const comparisons: Record<Comparison, string> = es.caseFile.comparison.states;
  const requests: Record<RequestState, string> = es.caseFile.requests.states;
  expect(Object.keys(comparisons)).toHaveLength(3);
  expect(Object.keys(requests)).toHaveLength(3);
  await show(
    openView({
      type: "case",
      case: caseOf({
        lines: [hidden(1), revealed(2, "A", "Texto ficticio"), hidden(3)],
        comparison: "cotejado",
        requests: [
          {
            position: 1,
            state: "pendiente",
            cancellable: true,
            reactivable: false,
          },
          {
            position: 3,
            state: "cancelada",
            cancellable: false,
            reactivable: true,
          },
        ],
      }),
    }),
  );
  expect(screen.getByText("cotejado").tagName).toBe("STRONG");
  const pending = screen.getByText("Mensaje 01 · pendiente").parentElement;
  const cancelled = screen.getByText("Mensaje 03 · cancelada").parentElement;
  // Cada petición ofrece solo lo que el núcleo admite para ella.
  expect(pending?.querySelectorAll("button")).toHaveLength(1);
  expect(pending?.textContent).toContain("Cancelar petición");
  expect(cancelled?.querySelectorAll("button")).toHaveLength(1);
  expect(cancelled?.textContent).toContain("Reactivar petición");
});

const FORMS = { one: "uno", other: "varios" };
const COUNTS = [0, 1, 2, 3, 11, 21, 100];
const LISTS = [
  [],
  ["02"],
  ["02", "03"],
  ["02", "03", "04"],
  ["1", "2", "3", "4"],
];

it("plurales: `Intl` no trae datos del aranés en este motor y sí de los otros seis", () => {
  const without = LOCALES.filter(
    (locale) => !hasIntlData(Intl.PluralRules, locale),
  );
  expect(without).toEqual(["oc-aranes"]);
  expect(hasIntlData(Intl.ListFormat, "oc-aranes")).toBe(false);
  // Sin la reserva, `Intl` enumeraría en el idioma del sistema sin avisar.
  expect(new Intl.ListFormat("oc-aranes").resolvedOptions().locale).not.toMatch(
    /^oc/,
  );
});

it.each(LOCALES.filter((locale) => locale !== "oc-aranes"))(
  "plurales: la reserva de «%s» da lo mismo que `Intl`",
  (locale) => {
    const native = pluralFor(locale, true);
    const fallback = pluralFor(locale, false);
    for (const count of COUNTS)
      expect(fallback(count, FORMS)).toBe(native(count, FORMS));
    const nativeList = listFor(locale, true);
    const fallbackList = listFor(locale, false);
    for (const items of LISTS)
      expect(fallbackList(items)).toBe(nativeList(items));
  },
);

it("plurales: el aranés usa su reserva: singular solo para el uno y enumeración con «e»", () => {
  const plural = pluralFor("oc-aranes");
  expect(COUNTS.map((count) => plural(count, FORMS))).toEqual([
    "varios",
    "uno",
    "varios",
    "varios",
    "varios",
    "varios",
    "varios",
  ]);
  expect(plural(1, { other: "siempre" })).toBe("siempre");
  const list = listFor("oc-aranes");
  expect(LISTS.map(list)).toEqual([
    "",
    "02",
    "02 e 03",
    "02, 03 e 04",
    "1, 2, 3 e 4",
  ]);
  const aranes = formatFor("oc-aranes");
  expect(aranes.list(["02", "03", "04"])).toBe("02, 03 e 04");
  // Tampoco las cifras toman el formato del sistema: millares y coma decimal.
  expect(aranes.integer(50_000)).toBe("50 000");
  expect(aranes.mebibytes(1_572_864)).toBe("1,5");
});

/** Conjunción con la que cada idioma cierra una enumeración. */
const CONJUNCTION: Record<Locale, string> = {
  es: "02, 03 y 04",
  en: "02, 03, and 04",
  ca: "02, 03 i 04",
  "ca-valencia": "02, 03 i 04",
  eu: "02, 03 eta 04",
  gl: "02, 03 e 04",
  "oc-aranes": "02, 03 e 04",
};

it.each(LOCALES)(
  "plurales: «%s» enumera y concuerda con su propia gramática",
  (locale) => {
    const t = messagesFor(locale);
    const format = formatFor(locale);
    expect(format.list(["02", "03", "04"])).toBe(CONJUNCTION[locale]);
    // Singular y plural son frases distintas, y cada una enseña su cantidad.
    for (const phrase of [
      (count: number) => format.plural(t.draft.count, count, { chosen: "1" }),
      (count: number) =>
        format.plural(t.caseFile.authorized.count, count, { authorized: "1" }),
      (count: number) =>
        format.plural(t.review.summary, count, { source: "Telegram Desktop" }),
      (count: number) =>
        format.plural(t.codes.instructions, count, { bytes: "913" }),
    ]) {
      const one = phrase(1).replaceAll("1", "#");
      const many = phrase(5).replaceAll("5", "#");
      expect(one).not.toBe(many);
      expect(phrase(2).replaceAll("2", "#")).toBe(many);
      expect(phrase(0).replaceAll("0", "#")).toBe(many);
    }
    const { summary } = t.preview;
    expect(format.plural(summary.plain, 1, { positions: "02" })).not.toBe(
      format.plural(summary.plain, 2, { positions: "02" }),
    );
    expect(format.form(summary.labelled, 1)).not.toBe(
      format.form(summary.labelled, 2),
    );
  },
);

it("cifras: un mebibyte son 1024 × 1024 bytes y un tamaño no separa millares ni alarga decimales", () => {
  // 1 100 000 bytes son 1,049 MiB: con mebibytes de otro tamaño ya sería 1,1.
  expect(format.mebibytes(1_100_000)).toBe("1");
  expect(format.mebibytes(5_000 * 1024 * 1024)).toBe("5000");
  expect(format.hundredths(123_456)).toBe("1234,56");
});

it("cifras: sin datos del idioma rigen los del castellano, no los del sistema", () => {
  const created = vi.spyOn(Intl, "NumberFormat");
  numbersFor("oc-aranes", false);
  expect(created.mock.calls.map(([locale]) => locale)).toEqual([
    "es",
    "es",
    "es",
  ]);
  created.mockClear();
  numbersFor("gl", true);
  expect(created.mock.calls.map(([locale]) => locale)).toEqual([
    "gl",
    "gl",
    "gl",
  ]);
  created.mockRestore();
});

it("plurales: con datos del idioma, las reglas son las suyas y no las del sistema", () => {
  const created = vi.spyOn(Intl, "PluralRules");
  pluralFor("eu", true);
  expect(created.mock.calls).toEqual([["eu"]]);
  created.mockRestore();
});

it("texto con huecos: un hueco sin nombre de marca entrega texto vacío a la función que lo pinta", () => {
  const inner = vi.fn((text: string) => `[${text}]`);
  const { container } = render(
    <Rich
      text="antes {dato} y <b>dentro</b> después"
      slots={{ dato: inner, b: inner }}
    />,
  );
  expect(container.textContent).toBe("antes [] y [dentro] después");
  expect(inner.mock.calls).toEqual([[""], ["dentro"]]);
});
