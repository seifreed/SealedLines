import { render, screen } from "@testing-library/react";
import { es } from "../../i18n/es";
import { fill } from "../../i18n/format";
import type { ImportReason } from "../../ipc/types";
import { expectAccessible, openView, show, viewOf } from "../../test/harness";
import { ImportHelp } from "./ImportHelp";

const cases = openView(
  { type: "cases", page: 0, cases: [], has_next: false },
  "source",
);

it("F01: un archivo no reconocido explica qué se esperaba y que nada se guardó", async () => {
  const { container } = await show({
    ...cases,
    error: "El archivo no tiene el formato de una conversación exportada",
    error_code: "IMP_HEADER",
    help: { topic: "import", reason: "header" },
  });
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
  await expectAccessible();
});

it("F01: un fallo que no es de lectura no muestra la ayuda de exportación", async () => {
  await show({
    ...cases,
    error: "El tramo cruza un evento",
    error_code: "IMP_BARRIER",
  });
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
    const { limits } = viewOf();
    const { container } = render(
      <ImportHelp reason={reason} limits={limits} />,
    );
    // Megabytes y registros de los límites sintéticos, como los escribe «es».
    const explanation = fill(es.importHelp.reasons[reason], {
      megabytes: "10",
      records: "50 000",
    });
    expect(screen.getByText(explanation)).toBeTruthy();
    expect(container.textContent).not.toContain("IMP_");
    expect(screen.getByText("No se ha guardado nada.").tagName).toBe("STRONG");
    expect(container.querySelectorAll("ol > li")).toHaveLength(7);
  },
);

it("F01: los límites que cita la ayuda son los que envía el núcleo", () => {
  const limits = viewOf().limits;
  const { rerender } = render(<ImportHelp reason="size" limits={limits} />);
  screen.getByText(
    "El archivo ocupa más de 10 MB. No hemos leído solo una parte: no se ha leído nada.",
  );
  rerender(<ImportHelp reason="count" limits={limits} />);
  screen.getByText(
    "La conversación tiene más de 50 000 mensajes. No hemos leído solo una parte: no se ha leído nada.",
  );
  // Con otros límites, otros textos: ninguna cifra está escrita en el catálogo.
  const other = {
    ...limits,
    import_max_bytes: 2.5 * 1024 * 1024,
    import_max_records: 1_234_567,
  };
  rerender(<ImportHelp reason="size" limits={other} />);
  screen.getByText(/ocupa más de 2,5 MB/);
  rerender(<ImportHelp reason="count" limits={other} />);
  screen.getByText(/más de 1 234 567 mensajes/);
});
