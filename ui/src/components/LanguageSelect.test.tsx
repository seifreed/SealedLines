// El idioma de la interfaz: se elige en la cabecera, cambia en caliente sin
// hablar con el núcleo y se anota en `<html lang>`.
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { App } from "../App";
import { CATALOGS, LOCALES, LOCALE_NAMES, type Locale } from "../i18n/catalog";
import { I18nProvider } from "../i18n/I18nProvider";
import { detectLocale, toLocale } from "../i18n/locales";
import {
  casesOf,
  core,
  emit,
  expectAccessible,
  importOf,
  openView,
  previewOf,
  project,
  requested,
  plain,
  rowOf,
  settled,
  viewOf,
  type View,
} from "../test/harness";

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
  vi.restoreAllMocks();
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

it("idioma: se cambia en caliente, sin perder la pantalla ni hablar con el núcleo", async () => {
  const user = await showIn("es");
  expect(document.documentElement.lang).toBe("es");
  screen.getByText(CATALOGS.es.app.motto);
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

it("idioma: cambiarlo no relanza el sondeo ni vuelve a suscribir los avisos del núcleo", async () => {
  const polling = vi
    .spyOn(globalThis, "setInterval")
    .mockReturnValue(0 as never);
  vi.spyOn(globalThis, "clearInterval").mockImplementation(() => undefined);
  core.view = openView(casesOf());
  render(
    <I18nProvider locale="es">
      <App />
    </I18nProvider>,
  );
  await settled();
  const user = userEvent.setup();
  const subscribed = [...core.subscriptions];
  expect([...subscribed].sort()).toEqual([
    "+privacy-cover",
    "+privacy-focus",
    "+privacy-lock",
    "+vault-status",
  ]);
  const listeners = new Map(core.listeners);
  const calls = core.calls.length;
  for (const name of ["English", "Català", "Euskara", "Castellano"])
    await user.selectOptions(selector(), name);
  await settled();
  // Ni una baja ni un alta: no hay ventana en la que un aviso se pierda.
  expect(core.subscriptions).toEqual(subscribed);
  expect(new Map(core.listeners)).toEqual(listeners);
  // Ni una llamada al núcleo, tampoco de sondeo.
  expect(core.calls.length).toBe(calls);
  expect(polling).toHaveBeenCalledExactlyOnceWith(expect.any(Function), 1000);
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

it("idioma: lo que dice el núcleo, ya en pantalla, cambia con el idioma y conserva sus datos", async () => {
  const user = await showIn(
    "es",
    viewOf({
      notice: { key: "grant_verified", args: { position: 7 } },
      error: { key: "import_count", args: { max_records: 50_000 } },
    }),
  );
  screen.getByText("El mensaje 07 coincide con el recibo inicial");
  screen.getByText("El archivo tiene más de 50 000 registros");
  await user.selectOptions(selector(), "English");
  expect(screen.getByRole("status").textContent).toBe(
    "Message 07 matches the initial receipt",
  );
  expect(screen.getByRole("alert").textContent).toBe(
    "The file has more than 50,000 records",
  );
  await user.selectOptions(selector(), "Euskara");
  expect(screen.getByRole("alert").textContent).toBe(
    CATALOGS.eu.core.refusals.import_count.replace("{max_records}", "50.000"),
  );
});

it("idioma: un aviso propio nacido en un idioma se lee en el que se elija después", async () => {
  const user = await showIn("en", openView(casesOf()));
  core.zoom.mockRejectedValueOnce(new Error("Fallo ficticio"));
  await user.click(screen.getByRole("button", { name: "Zoom to 200%" }));
  expect((await screen.findByRole("alert")).textContent).toBe(
    CATALOGS.en.errors.zoom,
  );
  await user.selectOptions(selector(), "Català");
  expect(screen.getByRole("alert").textContent).toBe(CATALOGS.ca.errors.zoom);
  // El aviso de bloqueo de la interfaz, igual: nace en catalán, se lee en gallego.
  emit("privacy-lock");
  expect(screen.getByRole("status").textContent).toBe(
    CATALOGS.ca.errors.locked,
  );
  await user.selectOptions(selector(), "Galego");
  expect(screen.getByRole("status").textContent).toBe(
    CATALOGS.gl.errors.locked,
  );
});

it("idioma: el rechazo del adaptador se lee en el idioma activo; uno irreconocible, con el texto propio", async () => {
  const user = await showIn("en", openView(casesOf()));
  core.rejection = { key: "task_failed" };
  await user.click(screen.getByRole("button", { name: "Lock" }));
  expect((await screen.findByRole("alert")).textContent).toBe(
    CATALOGS.en.core.rejections.task_failed,
  );
  await user.selectOptions(selector(), "Castellano");
  expect(screen.getByRole("alert").textContent).toBe(
    "No se pudo completar la operación",
  );
  core.rejection = "Texto que el adaptador ya no envía";
  await user.click(screen.getByRole("button", { name: "Bloquear" }));
  expect((await screen.findByRole("alert")).textContent).toBe(
    CATALOGS.es.errors.rejected,
  );
});

it("idioma: las advertencias del importador se traducen; lo que escribió la persona, nunca", async () => {
  await showIn(
    "en",
    openView(
      importOf({
        rows: [
          rowOf({ warnings: ["invisible"], text: plain("Elige un modo") }),
        ],
      }),
      "source",
    ),
  );
  screen.getByText(CATALOGS.en.core.warnings.invisible);
  // El cuerpo de un mensaje nunca se traduce, aunque coincida con un texto del catálogo.
  screen.getByText("Elige un modo");
  await project(
    openView({ type: "range", lines: [], warnings: ["invisible"] }, "source"),
  );
  screen.getByText(CATALOGS.en.core.warnings.invisible);
  await project(
    openView(
      casesOf({
        cases: [
          { id: "abc123def456", label: null, short_id: "abc123" },
          { id: "b", label: "Recibo de marzo…", short_id: "b" },
          { id: "c", label: "Elige un modo", short_id: "c" },
        ],
      }),
    ),
  );
  // Sin etiqueta, el nombre lo compone la interfaz en su idioma.
  screen.getByText("Receipt abc123…");
  // Una etiqueta de la persona se enseña tal cual, se parezca a lo que se parezca.
  screen.getByText("Recibo de marzo…");
  screen.getByText("Elige un modo");
});

it("idioma: el inicial sale de las preferencias del sistema y, si ninguna sirve, es el castellano", () => {
  expect(detectLocale(["en-US", "es"])).toBe("en");
  expect(detectLocale(["fr-FR", "gl-ES", "en"])).toBe("gl");
  expect(detectLocale(["ca-ES"])).toBe("ca");
  expect(detectLocale(["ca-ES-valencia"])).toBe("ca-valencia");
  expect(detectLocale(["ca-valencia"])).toBe("ca-valencia");
  // «valencia» solo es una variante del catalán: en otra lengua no dice nada.
  expect(detectLocale(["es-valencia"])).toBe("es");
  expect(detectLocale(["fr-valencia", "gl"])).toBe("gl");
  expect(detectLocale(["oc"])).toBe("oc-aranes");
  expect(detectLocale(["oc-ES-aranes"])).toBe("oc-aranes");
  expect(detectLocale(["EU"])).toBe("eu");
  expect(detectLocale(["es-419"])).toBe("es");
  expect(detectLocale(["fr", "de-DE", ""])).toBe("es");
  expect(detectLocale([])).toBe("es");
  expect(toLocale("gl")).toBe("gl");
  expect(toLocale("fr")).toBeUndefined();
});

it("idioma: el diálogo nativo de archivos recibe el nombre de su filtro en el idioma activo", async () => {
  const user = await showIn(
    "en",
    openView(casesOf({ can_import: true }), "source"),
  );
  await user.click(
    screen.getByRole("button", { name: CATALOGS.en.cases.import }),
  );
  await user.click(
    screen.getByRole("button", { name: CATALOGS.en.cases.open.source }),
  );
  expect(requested()).toEqual([
    { type: "import", filter: "Exported conversation" },
    { type: "choose_exchange", filter: "SealedLines file" },
  ]);
});

it.each(LOCALES)(
  "idioma: los nombres de filtro en «%s» son una línea escrita que el núcleo admite",
  (locale) => {
    // El núcleo rechaza la acción con un nombre vacío, de varias líneas o de
    // más de 64 caracteres (`DialogLabel::MAX_CHARS`).
    for (const label of Object.values(CATALOGS[locale].dialogs)) {
      expect(label.trim()).not.toBe("");
      expect(label).not.toMatch(/\p{Cc}/u);
      expect(Array.from(label).length).toBeLessThanOrEqual(64);
    }
  },
);

it("idioma: el diálogo de guardar recibe el nombre de archivo en el idioma activo", async () => {
  const user = await showIn(
    "en",
    openView(
      { type: "preview", preview: previewOf({ purpose: "grant" }) },
      "source",
    ),
  );
  await user.click(
    screen.getByRole("button", {
      name: CATALOGS.en.preview.accept.outgoing,
    }),
  );
  expect(requested()).toEqual([
    {
      type: "decide",
      preview_id: "ticket",
      approve: true,
      confirm_all: false,
      file: "extension",
    },
  ]);
});

it.each(LOCALES)(
  "idioma: los nombres de archivo en «%s» son los que el núcleo admite",
  (locale) => {
    // El núcleo rechaza la acción con un nombre vacío, de varias líneas, de
    // más de 64 caracteres, con separadores de ruta o que empiece por punto
    // (`OutputName`), y le añade la extensión.
    const names = Object.values(CATALOGS[locale].files);
    expect(names).toHaveLength(3);
    expect(new Set(names).size).toBe(3);
    for (const name of names) {
      expect(name.trim()).not.toBe("");
      expect(name).not.toMatch(/\p{Cc}|[/\\:]/u);
      expect(name.startsWith(".")).toBe(false);
      expect(name).not.toMatch(/\.slines$/);
      expect(Array.from(name).length).toBeLessThanOrEqual(64);
    }
  },
);
