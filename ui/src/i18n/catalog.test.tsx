import { render, screen } from "@testing-library/react";
import {
  CATALOGS,
  DEFAULT_LOCALE,
  LOCALES,
  messagesFor,
  type Locale,
} from "./catalog";
import { entryPaths } from "../test/catalogPaths";
import { es } from "./es";
import { I18nProvider, useMessages } from "./I18nProvider";
import { pluralFor } from "./plural";
import { Rich } from "./Rich";

const reference = entryPaths(es).sort();

it("i18n: el castellano es el idioma de referencia y los siete tienen catálogo", () => {
  expect(DEFAULT_LOCALE).toBe("es");
  expect(CATALOGS.es).toBe(es);
  expect(LOCALES).toEqual([
    "es",
    "en",
    "ca",
    "ca-valencia",
    "eu",
    "gl",
    "oc-aranes",
  ]);
  expect(Object.keys(CATALOGS)).toEqual([...LOCALES]);
  expect(reference.length).toBeGreaterThan(350);
  // Cada idioma tiene su propio catálogo: ninguno recurre al de otro.
  expect(new Set(LOCALES.map(messagesFor)).size).toBe(LOCALES.length);
});

it("i18n: la comparación detecta una clave que falta, una que sobra y un texto que debía ser formas plurales", () => {
  const { motto, ...rest } = es.app;
  const missing = { ...es, app: rest };
  const extra = { ...es, app: { ...es.app, sobrante: motto } };
  const wrongKind = { ...es, draft: { ...es.draft, count: "Mensajes" } };
  const shorter = {
    ...es,
    range: { ...es.range, checks: { boundaries: es.range.checks.boundaries } },
  };
  for (const catalog of [missing, extra, wrongKind, shorter])
    expect(entryPaths(catalog).sort()).not.toEqual(reference);
  expect(reference).toContain("app.motto:string");
  expect(reference).toContain("pager.page:string");
  expect(reference).toContain("draft.count:plural");
  // Las formas que escribe cada idioma no cambian la entrada.
  expect(entryPaths({ count: { other: "Mensajes" } })).toEqual([
    "count:plural",
  ]);
  expect(reference).toContain("range.checks.warnings:string");
});

function Motto() {
  return <p>{useMessages().app.motto}</p>;
}

it("i18n: el proveedor entrega el catálogo del idioma pedido y, sin él, rige el de referencia", () => {
  const { rerender } = render(
    <I18nProvider locale={"en" satisfies Locale}>
      <Motto />
    </I18nProvider>,
  );
  screen.getByText(CATALOGS.en.app.motto);
  expect(document.documentElement.lang).toBe("en");
  rerender(
    <I18nProvider>
      <Motto />
    </I18nProvider>,
  );
  screen.getByText(es.app.motto);
  expect(document.documentElement.lang).toBe("es");
  rerender(<Motto />);
  screen.getByText(es.app.motto);
});

it("i18n: el plural sigue la gramática de cada idioma y recurre a «other»", () => {
  const forms = { one: "uno", other: "varios" };
  const spanish = pluralFor("es");
  expect([0, 1, 2, 21].map((count) => spanish(count, forms))).toEqual([
    "varios",
    "uno",
    "varios",
    "varios",
  ]);
  // El castellano tiene una forma propia para los millones; aquí no se da.
  expect(spanish(1_000_000, forms)).toBe("varios");
  expect(pluralFor("en")(1, { other: "siempre" })).toBe("siempre");
});

it("i18n: una frase con huecos y marcas es una sola entrada y los datos nunca se interpretan", () => {
  const { container } = render(
    <p>
      <Rich
        text="Antes {dato} y <fuerte>marcado</fuerte>, {ausente} y <otra>sin hueco</otra>."
        slots={{
          dato: <code>{"{dato} <fuerte>x</fuerte>"}</code>,
          fuerte: (text) => <strong>{text}</strong>,
        }}
      />
    </p>,
  );
  expect(container.innerHTML).toBe(
    "<p>Antes <code>{dato} &lt;fuerte&gt;x&lt;/fuerte&gt;</code> y <strong>marcado</strong>, {ausente} y &lt;otra&gt;sin hueco&lt;/otra&gt;.</p>",
  );
});
