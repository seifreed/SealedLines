import { fireEvent, render, screen, within } from "@testing-library/react";
import { expectAccessible, exposureOf } from "../test/harness";
import { AppFooter } from "./AppFooter";
import { AppHeader } from "./AppHeader";
import { CoveredView } from "./CoveredView";
import { ExposureReport } from "./ExposureReport";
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

it("diálogo: toma el título como nombre, Escape cancela y el foco vuelve a quien lo abrió", () => {
  const onCancel = vi.fn();
  const { rerender } = render(<button>Abrir</button>);
  const opener = screen.getByRole("button", { name: "Abrir" });
  opener.focus();
  rerender(
    <>
      <button>Abrir</button>
      <Modal title="Título ficticio" onCancel={onCancel}>
        <p>Cuerpo ficticio</p>
      </Modal>
    </>,
  );
  const dialog = screen.getByRole("dialog", { name: "Título ficticio" });
  expect(dialog.hasAttribute("open")).toBe(true);
  fireEvent(dialog, new Event("cancel", { cancelable: true }));
  expect(onCancel).toHaveBeenCalledOnce();
  rerender(<button>Abrir</button>);
  expect(screen.queryByRole("dialog")).toBeNull();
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
          alias: "B",
          text: "<b>Texto literal</b> https://invalid.test",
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
  expect(screen.getByText("98,83 %")).toBeTruthy();
  expect(screen.getByText("253")).toBeTruthy();
  expect(screen.getByText(/no una medida de anonimato/)).toBeTruthy();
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
        { kind: "revealed", position: 1, alias: "A", text: "Uno ficticio" },
        { kind: "revealed", position: 2, alias: "B", text: "Dos ficticio" },
        { kind: "revealed", position: 3, alias: "A", text: "Tres ficticio" },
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
  fireEvent.click(screen.getByRole("button", { name: "Volver a esta vista" }));
  expect(onUncover).toHaveBeenCalledOnce();
});
