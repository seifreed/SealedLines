// El idioma de la interfaz: se elige en la cabecera, cambia en caliente sin
// hablar con el núcleo y se anota en `<html lang>`.
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { App } from "../App";
import { CATALOGS, LOCALES, LOCALE_NAMES, type Locale } from "../i18n/catalog";
import { I18nProvider } from "../i18n/I18nProvider";
import { detectLocale, toLocale } from "../i18n/locales";
import {
  core,
  expectAccessible,
  importOf,
  openView,
  project,
  requested,
  rowOf,
  settled,
  viewOf,
} from "../test/harness";
import type { View } from "../ipc/types";

/** Pinta la aplicación con su proveedor de idioma, como hace el arranque. */
async function showIn(locale: Locale | undefined, view?: View) {
  if (view) core.view = view;
  render(
    locale ? (
      <I18nProvider locale={locale}>
        <App />
      </I18nProvider>
    ) : (
      <I18nProvider>
        <App />
      </I18nProvider>
    ),
  );
  await settled();
  return userEvent.setup();
}

const selector = () => screen.getByRole<HTMLSelectElement>("combobox");

afterEach(() => {
  document.documentElement.lang = "es";
});

it("idioma: el selector tiene nombre accesible y ofrece los siete idiomas con su propio nombre", async () => {
  await showIn(undefined);
  const select = screen.getByRole("combobox", { name: "Idioma" });
  expect(select).toHaveProperty("value", "es");
  const options = within(select).getAllByRole<HTMLOptionElement>("option");
  expect(options.map((option) => option.textContent)).toEqual([
    "Castellano",
    "English",
    "Català",
    "Valencià",
    "Euskara",
    "Galego",
    "Aranés",
  ]);
  // Cada nombre lleva su idioma, para que se pronuncie como corresponde.
  expect(options.map((option) => option.lang)).toEqual([...LOCALES]);
  expect(options.map((option) => option.value)).toEqual([...LOCALES]);
  await expectAccessible();
});

it("idioma: se cambia en caliente con el teclado, sin perder la pantalla ni hablar con el núcleo", async () => {
  const user = await showIn("es");
  expect(document.documentElement.lang).toBe("es");
  screen.getByText(CATALOGS.es.app.motto);
  selector().focus();
  await user.keyboard("{ArrowDown}");
  await user.selectOptions(selector(), "English");
  expect(document.documentElement.lang).toBe("en");
  screen.getByRole("combobox", { name: "Language" });
  screen.getByText("Share one message. Keep the rest private.");
  screen.getByRole("button", { name: "Panic wipe" });
  expect(screen.queryByText(CATALOGS.es.app.motto)).toBeNull();
  await user.selectOptions(selector(), LOCALE_NAMES["oc-aranes"]);
  expect(document.documentElement.lang).toBe("oc-aranes");
  screen.getByText(CATALOGS["oc-aranes"].app.motto);
  // Elegir idioma es cosa de la interfaz: el núcleo no recibe ninguna acción.
  expect(requested()).toEqual([]);
});

it.each(LOCALES)(
  "idioma: la pantalla inicial en «%s» es accesible y anota su idioma",
  async (locale) => {
    await showIn(locale);
    const t = CATALOGS[locale];
    expect(document.documentElement.lang).toBe(locale);
    expect(selector().value).toBe(locale);
    screen.getByRole("combobox", { name: t.app.language });
    screen.getByRole("button", { name: t.home.demo });
    screen.getByRole("button", { name: t.app.panic });
    await expectAccessible();
  },
);

it("idioma: los avisos y fallos que redacta el núcleo se leen en el idioma elegido", async () => {
  const user = await showIn(
    "es",
    viewOf({
      message: "Almacén abierto. La frase no tiene recuperación remota",
      error: "El mensaje 07 coincide con el recibo inicial",
    }),
  );
  screen.getByText("Almacén abierto. La frase no tiene recuperación remota");
  await user.selectOptions(selector(), "English");
  expect(screen.getByRole("status").textContent).toBe(
    "Vault open. The passphrase has no remote recovery",
  );
  expect(screen.getByRole("alert").textContent).toBe(
    "Message 07 matches the initial receipt",
  );
  // Un texto que el catálogo no conoce se enseña como llega, sin perderse.
  await project(viewOf({ message: "Aviso ficticio sin entrada" }));
  expect(screen.getByRole("status").textContent).toBe(
    "Aviso ficticio sin entrada",
  );
});

it("idioma: las advertencias del importador y el nombre de un recibo sin etiqueta se traducen; los datos de la persona, no", async () => {
  const warning = "Hay caracteres invisibles o bidireccionales";
  await showIn(
    "en",
    openView(
      importOf({
        rows: [rowOf({ warnings: [warning], text: "Elige un modo" })],
      }),
      "source",
    ),
  );
  screen.getByText(CATALOGS.en.core.warnings.invisible);
  // El cuerpo de un mensaje nunca se traduce, aunque coincida con un texto del núcleo.
  screen.getByText("Elige un modo");
  await project(
    openView({ type: "range", lines: [], warnings: [warning] }, "source"),
  );
  screen.getByText(CATALOGS.en.core.warnings.invisible);
  await project(
    openView({
      type: "cases",
      page: 0,
      cases: [
        { id: "a", label: "Recibo abc123…" },
        { id: "b", label: "Elige un modo" },
      ],
      has_next: false,
    }),
  );
  screen.getByText("Receipt abc123…");
  screen.getByText("Elige un modo");
});

it("idioma: el inicial sale de las preferencias del sistema y, si ninguna sirve, es el castellano", () => {
  expect(detectLocale(["en-US", "es"])).toBe("en");
  expect(detectLocale(["fr-FR", "gl-ES", "en"])).toBe("gl");
  expect(detectLocale(["ca-ES"])).toBe("ca");
  expect(detectLocale(["ca-ES-valencia"])).toBe("ca-valencia");
  expect(detectLocale(["ca-valencia"])).toBe("ca-valencia");
  expect(detectLocale(["oc"])).toBe("oc-aranes");
  expect(detectLocale(["oc-ES-aranes"])).toBe("oc-aranes");
  expect(detectLocale(["EU"])).toBe("eu");
  expect(detectLocale(["es-419"])).toBe("es");
  expect(detectLocale(["fr", "de-DE", ""])).toBe("es");
  expect(detectLocale([])).toBe("es");
  expect(toLocale("gl")).toBe("gl");
  expect(toLocale("fr")).toBeUndefined();
});
