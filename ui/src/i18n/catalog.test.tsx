import { render, screen } from "@testing-library/react";
import {
  CATALOGS,
  DEFAULT_LOCALE,
  LOCALES,
  entryPaths,
  messagesFor,
  type Locale,
  type Messages,
} from "./catalog";
import { es } from "./es";
import { I18nProvider, useMessages } from "./I18nProvider";
import { pluralFor } from "./plural";
import { Rich } from "./Rich";

const reference = entryPaths(es).sort();

it("i18n: el castellano es el idioma de referencia y el único activo", () => {
  expect(DEFAULT_LOCALE).toBe("es");
  expect(CATALOGS.es).toBe(es);
  expect(Object.keys(CATALOGS)).toEqual(["es"]);
  expect(LOCALES).toEqual([
    "es",
    "en",
    "ca",
    "ca-valencia",
    "eu",
    "gl",
    "oc-aranes",
  ]);
  expect(reference.length).toBeGreaterThan(250);
});

it.each(Object.entries(CATALOGS))(
  "i18n: el catálogo «%s» tiene exactamente las claves de «es»",
  (_locale, catalog) => {
    expect(entryPaths(catalog).sort()).toEqual(reference);
  },
);

it("i18n: la comparación detecta una clave que falta, una que sobra y un texto que debía ser función", () => {
  const { motto, ...rest } = es.app;
  const missing = { ...es, app: rest };
  const extra = { ...es, app: { ...es.app, sobrante: motto } };
  const wrongKind = { ...es, pager: { page: "Página" } };
  const shorter = {
    ...es,
    range: { ...es.range, checks: { boundaries: es.range.checks.boundaries } },
  };
  for (const catalog of [missing, extra, wrongKind, shorter])
    expect(entryPaths(catalog).sort()).not.toEqual(reference);
  expect(reference).toContain("app.motto:string");
  expect(reference).toContain("pager.page:function");
  expect(reference).toContain("range.checks.warnings:string");
});

it("i18n: un idioma previsto y aún sin traducir recurre al de referencia", () => {
  for (const locale of LOCALES) expect(messagesFor(locale)).toBe(es);
});

function Motto() {
  return <p>{useMessages().app.motto}</p>;
}

it("i18n: el proveedor entrega el catálogo del idioma pedido y, sin él, rige el de referencia", () => {
  const other: Messages = { ...es, app: { ...es.app, motto: "Lema ficticio" } };
  CATALOGS.en = other;
  try {
    const { rerender } = render(
      <I18nProvider locale={"en" satisfies Locale}>
        <Motto />
      </I18nProvider>,
    );
    screen.getByText("Lema ficticio");
    rerender(
      <I18nProvider>
        <Motto />
      </I18nProvider>,
    );
    screen.getByText(es.app.motto);
    rerender(<Motto />);
    screen.getByText(es.app.motto);
  } finally {
    delete CATALOGS.en;
  }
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
