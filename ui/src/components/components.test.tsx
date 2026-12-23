import { fireEvent, render, screen } from "@testing-library/react";
import { ConfirmDialog } from "./ConfirmDialog";
import { Modal } from "./Modal";
import { PAGE_SIZE } from "../lib/rules";
import { Pager } from "./Pager";

it("paginación: la primera página no retrocede y una página incompleta no avanza", () => {
  const onPage = vi.fn();
  const { rerender } = render(
    <Pager
      page={0}
      count={PAGE_SIZE}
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
      count={PAGE_SIZE - 1}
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
