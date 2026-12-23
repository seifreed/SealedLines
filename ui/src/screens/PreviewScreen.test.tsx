import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { App } from "../App";
import {
  expectAccessible,
  hidden,
  openView as open,
  previewOf,
  requested,
  revealed,
  sent,
  show,
  core as state,
} from "../test/harness";
import type { Preview } from "../ipc/types";

const preview = (purpose: Preview["purpose"]): Preview =>
  previewOf({ purpose });

it("V17: compartir todo requiere confirmación adicional", async () => {
  state.view = open(
    {
      type: "preview",
      preview: previewOf({
        receipt_id: "public",
        label: "Destino",
        positions: [1],
        all_visible: true,
      }),
    },
    "source",
  );
  render(<App />);
  const button = await screen.findByRole("button", {
    name: "Confirmar y elegir dónde guardar",
  });
  expect((button as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(screen.getByRole("checkbox"));
  fireEvent.click(button);
  await waitFor(() =>
    expect(state.actions).toContainEqual({
      type: "commit",
      preview_id: "ticket",
      confirm_all: true,
    }),
  );
});

it("F05: una previsualización de entrega no muestra cuerpos ni alias", async () => {
  state.view = open({
    type: "preview",
    preview: previewOf({
      purpose: "delivery",
      receipt_id: "public",
      label: null,
      positions: [3],
    }),
  });
  render(<App />);
  await screen.findByRole("button", { name: "Guardar y mostrar mensajes" });
  expect(screen.queryByLabelText("Mensajes")).toBeNull();
});

it("QR: la revisión ofrece mostrar la salida como códigos", async () => {
  state.view = open({ type: "preview", preview: preview("initial") }, "source");
  const { unmount } = render(<App />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Mostrar como códigos" }),
  );
  await waitFor(() =>
    expect(sent("commit")).toEqual([
      { type: "commit", preview_id: "ticket", confirm_all: false, codes: true },
    ]),
  );
  unmount();
  state.view = open({ type: "preview", preview: preview("grant") }, "source");
  render(<App />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Mostrar como códigos" }),
  );
  await waitFor(() =>
    expect(sent("decide")).toEqual([
      {
        type: "decide",
        preview_id: "ticket",
        approve: true,
        confirm_all: false,
        codes: true,
      },
    ]),
  );
});

it("QR: una entrega recibida no ofrece códigos y todo el tramo exige confirmación", async () => {
  state.view = open({ type: "preview", preview: preview("delivery") });
  const { unmount } = render(<App />);
  await screen.findByRole("button", { name: "Guardar y mostrar mensajes" });
  expect(
    screen.queryByRole("button", { name: "Mostrar como códigos" }),
  ).toBeNull();
  unmount();
  state.view = open(
    {
      type: "preview",
      preview: { ...preview("initial"), all_visible: true },
    },
    "source",
  );
  render(<App />);
  const codes = await screen.findByRole<HTMLButtonElement>("button", {
    name: "Mostrar como códigos",
  });
  expect(codes.disabled).toBe(true);
  fireEvent.click(screen.getByRole("checkbox"));
  expect(codes.disabled).toBe(false);
});

it("una ampliación avisa de que no prueba identidad y se puede autorizar o denegar", async () => {
  const lines = [hidden(1), revealed(2, "A", "Contexto ficticio")];
  const { user } = show(
    open(
      {
        type: "preview",
        preview: previewOf({
          purpose: "grant",
          lines,
          cumulative: [...lines, revealed(3, "B", "Ya compartido")],
          previously_denied: true,
          exposure: {
            total: 3,
            shared: 2,
            private: 1,
            private_percent: "33,33",
          },
        }),
      },
      "source",
    ),
  );
  await screen.findByRole("heading", { name: "Compartir solo el 02" });
  await expectAccessible();
  const summary = screen.getByText("Destino ficticio").closest("p");
  expect(summary?.textContent).toBe(
    "Destinatario previsto según tu etiqueta: Destino ficticio. Posiciones: 02.",
  );
  screen.getByText(
    "Esta petición no prueba identidad. Comprueba quién te la ha enviado.",
  );
  screen.getByText(
    "Ya habías denegado esta posición. La decisión anterior no la autoriza.",
  );
  screen.getByRole("heading", { name: "Solo esta salida" });
  screen.getByRole("heading", { name: "Acumulado tras autorizar" });
  screen.getByRole("region", { name: "Informe de exposición" });
  expect(screen.getAllByText("Nuevo")).toHaveLength(2);
  expect(screen.getAllByText("Ya autorizado")).toHaveLength(1);
  await user.click(
    screen.getByRole("button", { name: "Confirmar y elegir dónde guardar" }),
  );
  await user.click(
    screen.getByRole("button", { name: "Denegar sin respuesta" }),
  );
  await user.click(screen.getByRole("button", { name: "Cancelar y volver" }));
  await waitFor(() =>
    expect(requested()).toEqual([
      {
        type: "decide",
        preview_id: "ticket",
        approve: true,
        confirm_all: false,
      },
      {
        type: "decide",
        preview_id: "ticket",
        approve: false,
        confirm_all: false,
      },
      { type: "discard" },
    ]),
  );
});

it("una entrega recibida se guarda sin etiqueta ni aviso de reenvío", async () => {
  const { user } = show(
    open({
      type: "preview",
      preview: previewOf({ purpose: "delivery", label: null }),
    }),
  );
  await screen.findByRole("heading", { name: "Conservar esta entrega" });
  await expectAccessible();
  screen.getByText("Resumen verificado · sin contenido hasta guardar");
  screen.getByText("Posiciones: 02.");
  expect(screen.queryByText(/Quien tenga el archivo/)).toBeNull();
  await user.click(
    screen.getByRole("button", { name: "Guardar y mostrar mensajes" }),
  );
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "accept_delivery", preview_id: "ticket" },
    ]),
  );
});
