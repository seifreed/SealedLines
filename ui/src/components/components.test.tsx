import { fireEvent, render, screen, within } from "@testing-library/react";
import { expectAccessible, exposureOf, plain, revealed } from "../test/harness";
import { AppFooter } from "./AppFooter";
import { AppHeader } from "./AppHeader";
import { CoveredView } from "./CoveredView";
import { ExposureReport } from "./ExposureReport";
import sharedShownText from "../../../contracts/shown-text.json";
import type { Segment } from "../ipc/types";
import { Lines } from "./Lines";
import { ConfirmDialog } from "./ConfirmDialog";
import { Modal } from "./Modal";
import { Pager } from "./Pager";

it("paginación: la primera página no retrocede y la última no avanza", () => {
  const onPage = vi.fn();
  const { rerender } = render(
    <Pager
      page={0}
      hasNext
      previous="Anterior"
      next="Siguiente"
      onPage={onPage}
    />,
  );
  expect(screen.getByRole("button", { name: "Anterior" })).toHaveProperty(
    "disabled",
    true,
  );
  expect(screen.queryByText("Página 1")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
  expect(onPage).toHaveBeenLastCalledWith(1);
  rerender(
    <Pager
      page={2}
      hasNext={false}
      previous="Anterior"
      next="Siguiente"
      showNumber
      onPage={onPage}
    />,
  );
  expect(screen.getByText("Página 3")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Siguiente" })).toHaveProperty(
    "disabled",
    true,
  );
  fireEvent.click(screen.getByRole("button", { name: "Anterior" }));
  expect(onPage).toHaveBeenLastCalledWith(1);
});

it("diálogo: toma el título como nombre, Escape cancela y el foco, que estaba dentro, vuelve a quien lo abrió", () => {
  const onCancel = vi.fn();
  const { rerender } = render(<button>Abrir</button>);
  const opener = screen.getByRole("button", { name: "Abrir" });
  opener.focus();
  rerender(
    <>
      <button>Abrir</button>
      <Modal title="Título ficticio" onCancel={onCancel}>
        <button>Dentro</button>
      </Modal>
    </>,
  );
  const dialog = screen.getByRole("dialog", { name: "Título ficticio" });
  expect(dialog.hasAttribute("open")).toBe(true);
  // Abierto, el foco está en el diálogo y no en quien lo abrió.
  expect(document.activeElement).toBe(
    screen.getByRole("button", { name: "Dentro" }),
  );
  fireEvent(dialog, new Event("cancel", { cancelable: true }));
  expect(onCancel).toHaveBeenCalledOnce();
  rerender(<button>Abrir</button>);
  expect(screen.queryByRole("dialog")).toBeNull();
  // El diálogo nativo se cierra, no solo sale del documento.
  expect(dialog.hasAttribute("open")).toBe(false);
  expect(document.activeElement).toBe(opener);
});

it("diálogo: sin ningún control dentro, el foco también vuelve a quien lo abrió", () => {
  const { rerender } = render(<button>Abrir</button>);
  const opener = screen.getByRole("button", { name: "Abrir" });
  opener.focus();
  rerender(
    <>
      <button>Abrir</button>
      <Modal title="Título ficticio" onCancel={vi.fn()}>
        <p>Cuerpo ficticio</p>
      </Modal>
    </>,
  );
  expect(document.activeElement).not.toBe(opener);
  rerender(<button>Abrir</button>);
  expect(document.activeElement).toBe(opener);
});

it("confirmación: solo ofrece códigos cuando hay esa variante", () => {
  const onConfirm = vi.fn();
  const onCodes = vi.fn();
  const { rerender } = render(
    <ConfirmDialog title="Confirmar" onConfirm={onConfirm} onCancel={vi.fn()}>
      <p>Cuerpo ficticio</p>
    </ConfirmDialog>,
  );
  expect(
    screen.queryByRole("button", { name: "Mostrar como códigos" }),
  ).toBeNull();
  rerender(
    <ConfirmDialog
      title="Confirmar"
      onConfirm={onConfirm}
      onCodes={onCodes}
      onCancel={vi.fn()}
    >
      <p>Cuerpo ficticio</p>
    </ConfirmDialog>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Mostrar como códigos" }));
  fireEvent.click(screen.getByRole("button", { name: "Confirmar" }));
  expect(onCodes).toHaveBeenCalledOnce();
  expect(onConfirm).toHaveBeenCalledOnce();
});

it("V23 V24: un hueco solo contiene posición y estado privado", () => {
  render(
    <Lines
      lines={[
        { kind: "private", position: 1 },
        {
          kind: "revealed",
          position: 3,
          alias: plain("B"),
          text: plain("<b>Texto literal</b> https://invalid.test"),
        },
      ]}
    />,
  );
  const rows = screen.getAllByRole("listitem");
  expect(rows[0]?.textContent).toBe("01Posición 1Mensaje privado");
  expect(rows[0]?.querySelector("[title],input,textarea")).toBeNull();
  expect(screen.queryByRole("link")).toBeNull();
  expect(
    screen.getByText("<b>Texto literal</b> https://invalid.test"),
  ).toBeTruthy();
  expect(document.querySelector("b")).toBeNull();
});

it("informe de exposición: porcentaje de huecos y aviso de cuerpos", () => {
  render(
    <ExposureReport
      report={exposureOf({
        total: 256,
        shared: 3,
        private: 253,
        private_hundredths: 9883,
      })}
    />,
  );
  screen.getByRole("heading", { name: "Información que quedará compartida" });
  expect(screen.getByText("98,83 %")).toBeTruthy();
  expect(screen.getByText("253")).toBeTruthy();
  expect(screen.getByText(/no una medida de anonimato/)).toBeTruthy();
  expect(
    screen
      .getAllByRole("row")
      .map((row) =>
        Array.from(row.querySelectorAll("th, td"), (cell) => cell.textContent),
      ),
  ).toEqual([
    ["Mensajes del tramo", "256"],
    ["Mensajes compartidos o reservados", "3"],
    ["Mensajes privados", "253"],
    ["Mensajes conservados en privado", "98,83 %"],
  ]);
});

it("informe de exposición: de la cabecera del archivo no cuenta nada, lo afirma en su texto", () => {
  const counts = { total: 9, shared: 4, private: 5, private_hundredths: 5556 };
  render(<ExposureReport report={exposureOf(counts)} />);
  expect(
    screen.getByText(/De la cabecera del archivo original no se comparte nada/),
  ).toBeTruthy();
  // Solo filas de mensajes: ninguna cifra sobre fechas o nombres.
  expect(screen.getAllByRole("rowheader")).toHaveLength(4);
});

it("tramo: cada posición dice su número, su alias y si es nueva, autorizada o solo de la fuente", () => {
  render(
    <Lines
      label="Tramo ficticio"
      source
      newPositions={[2]}
      authorizedPositions={[3]}
      lines={[
        revealed(1, "A", "Uno ficticio"),
        revealed(2, "B", "Dos ficticio"),
        revealed(3, "A", "Tres ficticio"),
      ]}
    />,
  );
  const rows = within(
    screen.getByRole("list", { name: "Tramo ficticio" }),
  ).getAllByRole("listitem");
  expect(rows.map((row) => row.textContent)).toEqual([
    "01Posición 1Alias ASolo túUno ficticio",
    "02Posición 2Alias BNuevoDos ficticio",
    "03Posición 3Alias AYa autorizadoTres ficticio",
  ]);
  // El cuerpo de un mensaje toma la dirección de su propio texto.
  expect(
    rows.map((row) => row.querySelector("p")?.getAttribute("dir")),
  ).toEqual(["auto", "auto", "auto"]);
});

it("tramo: la posición se lee entera con un lector de pantalla, que no oye las cifras sueltas", () => {
  render(<Lines lines={[{ kind: "private", position: 2 }]} />);
  const read = screen.getByText("Posición 2");
  // Un `span` sin rol no admite `aria-label`: lo que se lee es texto.
  expect(read.closest("[aria-label]")?.tagName).toBe("OL");
  expect(read.getAttribute("aria-hidden")).toBeNull();
  expect(read.className).toBe("visually-hidden");
  expect(screen.getByText("02").getAttribute("aria-hidden")).toBe("true");
});

it("carcasa: la cubierta, el pie y la cabecera son accesibles", async () => {
  const onUncover = vi.fn();
  render(
    <>
      <AppHeader
        mode={null}
        locked
        largeText={false}
        zoomPercent={200}
        onZoom={vi.fn()}
        onHome={vi.fn()}
        onLock={vi.fn()}
        onPanic={vi.fn()}
      />
      <CoveredView onUncover={onUncover} />
      <AppFooter />
    </>,
  );
  await expectAccessible();
  screen.getByText("Comparte un mensaje. Conserva el resto en privado.");
  screen.getByText("Bloqueado");
  expect(screen.queryByRole("button", { name: "Bloquear" })).toBeNull();
  expect(
    screen.getByRole("button", { name: "SealedLines · ir al inicio" })
      .innerHTML,
  ).toBe("Sealed<span>Lines</span>");
  screen.getByText("SealedLines · Sin conexión en ejecución");
  // El pie lleva, plegados bajo su título, el alcance y los límites.
  const scope = within(screen.getByRole("contentinfo")).getByRole("group");
  expect(scope.querySelector("summary")?.textContent).toBe(
    "Alcance y privacidad",
  );
  expect(
    Array.from(scope.querySelectorAll("p"), (text) =>
      text.textContent.slice(0, 40),
    ),
  ).toEqual([
    "SealedLines comprueba coherencia con un ",
    "El cifrado protege el almacén cerrado. N",
  ]);
  screen.getByText(
    "Vuelve a esta ventana para continuar. El almacén se bloquea por inactividad y por eventos del sistema.",
  );
  fireEvent.click(screen.getByRole("button", { name: "Volver a esta vista" }));
  expect(onUncover).toHaveBeenCalledOnce();
});

/** Casos que comparten el núcleo, Verify, el escritorio y Android. */
const shownCases = (): { name: string; text: string; segments: Segment[] }[] =>
  sharedShownText.cases.map(({ name, text, segments }) => ({
    name,
    text,
    segments: segments.map((segment) =>
      segment.code === undefined
        ? { text: segment.text }
        : { code: segment.code },
    ),
  }));

it("tramo: una inversión de dirección y un invisible se leen como su código, y lo que se selecciona o copia no lleva el carácter", () => {
  render(
    <Lines
      lines={[
        {
          kind: "revealed",
          position: 1,
          alias: [{ text: "B" }, { code: "U+200B" }],
          text: [{ text: "abc" }, { code: "U+202E" }, { text: "dcba" }],
        },
      ]}
    />,
  );
  const row = screen.getByRole("listitem");
  expect(row.textContent).toBe("01Posición 1Alias B[U+200B]abc[U+202E]dcba");
  // El código va aislado de la dirección del texto que lo rodea.
  const code = within(row).getByText("[U+202E]");
  expect(code.tagName).toBe("BDI");
  expect(code.getAttribute("dir")).toBe("ltr");
  // Seleccionar toda la fila es lo más que puede copiarse de ella.
  const selection = window.getSelection();
  selection?.selectAllChildren(row);
  expect(selection?.toString()).toBe(row.textContent);
});

it("tramo: los casos comunes de texto señalado se pintan con el código de cada carácter y sin ninguno en crudo", () => {
  // El conjunto es el del contrato; aquí no se repite.
  const ranges = sharedShownText.marked.map((written) => {
    const [first = "", last = first] = written.split("-");
    return [
      Number.parseInt(first.slice("U+".length), 16),
      Number.parseInt(last.slice("U+".length), 16),
    ] as const;
  });
  expect(ranges.length).toBeGreaterThan(0);
  const marked = {
    test: (shown: string) =>
      Array.from(shown).some((character) =>
        ranges.some(
          ([first, last]) =>
            (character.codePointAt(0) ?? 0) >= first &&
            (character.codePointAt(0) ?? 0) <= last,
        ),
      ),
  };
  const cases = shownCases();
  expect(cases.length).toBeGreaterThan(0);
  for (const { name, text, segments } of cases) {
    const { container, unmount } = render(
      <Lines
        lines={[{ kind: "revealed", position: 1, alias: [], text: segments }]}
      />,
    );
    const body = container.querySelector("p.body");
    const expected = segments
      .map((segment) =>
        "code" in segment ? `[${segment.code}]` : segment.text,
      )
      .join("");
    expect(body?.textContent, name).toBe(expected);
    expect(marked.test(body?.textContent ?? ""), name).toBe(false);
    // El caso es de verdad el del contrato: sus trozos nombran lo que el texto lleva.
    expect(marked.test(text), name).toBe(
      segments.some((segment) => "code" in segment),
    );
    unmount();
  }
});
