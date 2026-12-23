// Textos que dependen de un número o de un estado del núcleo: los decide el
// catálogo con las reglas del idioma, no una «s» fija ni un texto del núcleo.
import { screen } from "@testing-library/react";
import type { Comparison, RequestState } from "../ipc/types";
import {
  caseOf,
  hidden,
  openView,
  previewOf,
  revealed,
  show,
} from "../test/harness";
import { es } from "./es";
import { listFor } from "./list";

it("plurales: un solo mensaje, registro o posición se dice en singular", () => {
  expect(es.draft.count(1, 1)).toBe("Vas a compartir 1 de 1 mensaje.");
  expect(es.draft.count(1, 3)).toBe("Vas a compartir 1 de 3 mensajes.");
  expect(es.draft.count(0, 0)).toBe("Vas a compartir 0 de 0 mensajes.");
  expect(es.caseFile.authorized.count(1, 1)).toBe(
    "1 de 1 posición. La escritura local no confirma recepción.",
  );
  expect(es.caseFile.authorized.count(1, 2)).toBe(
    "1 de 2 posiciones. La escritura local no confirma recepción.",
  );
  expect(es.review.summary(1, "Telegram Desktop")).toMatch(/^1 registro · /);
  expect(es.review.summary(250, "Telegram Desktop")).toMatch(
    /^250 registros · /,
  );
  expect(es.review.record(4, [7, 7], false)).toBe("Registro 4 · línea 7");
  expect(es.review.record(4, [7, 9], true)).toBe(
    "Registro 4 · líneas 7–9 · Barrera",
  );
  expect(es.review.record(4, null, false)).toBe("Registro 4");
});

it("plurales: las posiciones se enumeran como pide el idioma y el artículo concuerda", () => {
  const { positions, title, summary } = es.preview;
  expect(positions(["02"])).toBe("02");
  expect(positions(["02", "03"])).toBe("02 y 03");
  expect(positions(["02", "03", "04"])).toBe("02, 03 y 04");
  expect(title.grant(positions(["02"]), 1)).toBe("Compartir solo el 02");
  expect(title.grant(positions(["02", "03"]), 2)).toBe(
    "Compartir solo los 02 y 03",
  );
  expect(summary.plain("02", 1)).toBe("Posición: 02.");
  expect(summary.plain("02 y 03", 2)).toBe("Posiciones: 02 y 03.");
  expect(summary.labelled(1)).toContain("Posición: {positions}.");
  expect(summary.labelled(2)).toContain("Posiciones: {positions}.");
  // Otro idioma enumera a su manera con la misma función.
  expect(listFor("en")(["02", "03", "04"])).toBe("02, 03, and 04");
});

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
          [1, "pendiente"],
          [3, "cancelada"],
        ],
        cancellable: [1],
        reactivable: [3],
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
