import { render, screen } from "@testing-library/react";
import axe from "axe-core";
import { App } from "../../App";
import { es } from "../../i18n/es";
import type { ImportReason } from "../../ipc/types";
import { openView, core as state } from "../../test/harness";
import { ImportHelp } from "./ImportHelp";

const cases = openView(
  { type: "cases", page: 0, cases: [], has_next: false },
  "source",
);

it("F01: un archivo no reconocido explica qué se esperaba y que nada se guardó", async () => {
  state.view = {
    ...cases,
    error: "El archivo no tiene el formato de una conversación exportada",
    error_code: "IMP_HEADER",
    help: { topic: "import", reason: "header" },
  };
  const { container } = render(<App />);
  await screen.findByRole("heading", {
    name: "No hemos podido leer este archivo",
  });
  expect(screen.getByRole("alert").textContent).not.toContain("IMP_");
  expect(container.textContent).not.toContain("IMP_HEADER");
  screen.getByText(/No reconocemos este archivo como una conversación/);
  screen.getByText(/elige la opción sin archivos multimedia/);
  screen.getByText(/result\.json/, { selector: "p" });
  screen.getByText("No se ha guardado nada.");
  screen.getByRole("button", { name: "Importar conversación" });
  const results = await axe.run(container);
  expect(results.violations).toEqual([]);
});

it("F01: un fallo que no es de lectura no muestra la ayuda de exportación", async () => {
  state.view = {
    ...cases,
    error: "El tramo cruza un evento",
    error_code: "IMP_BARRIER",
  };
  render(<App />);
  await screen.findByRole("alert");
  expect(
    screen.queryByRole("heading", {
      name: "No hemos podido leer este archivo",
    }),
  ).toBeNull();
});

const REASONS = [
  "input",
  "encoding",
  "header",
  "json",
  "size",
  "count",
] as const satisfies readonly ImportReason[];

it.each(REASONS)(
  "F01: el motivo %s tiene su propia explicación, sin mostrar el código",
  (reason) => {
    const { container } = render(<ImportHelp reason={reason} />);
    expect(screen.getByText(es.importHelp.reasons[reason])).toBeTruthy();
    expect(container.textContent).not.toContain("IMP_");
    expect(screen.getByText("No se ha guardado nada.").tagName).toBe("STRONG");
    expect(container.querySelectorAll("ol > li")).toHaveLength(7);
  },
);
