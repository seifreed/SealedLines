import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import {
  expectAccessible,
  exposureOf,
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
  await show(
    open(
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
    ),
  );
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
      file: "entrega",
    }),
  );
});

it("F05: una entrega recibida sin líneas no pinta ninguna lista de mensajes", async () => {
  await show(
    open({
      type: "preview",
      preview: previewOf({
        purpose: "delivery",
        receipt_id: "public",
        label: null,
        positions: [3],
      }),
    }),
  );
  await screen.findByRole("button", { name: "Guardar y mostrar mensajes" });
  expect(screen.queryByLabelText("Mensajes")).toBeNull();
});

it("la salida y el acumulado muestran sus propias líneas", async () => {
  await show(
    open(
      {
        type: "preview",
        preview: previewOf({
          purpose: "grant",
          lines: [revealed(2, "A", "Salida ficticia")],
          cumulative: [
            revealed(2, "A", "Salida ficticia"),
            revealed(3, "B", "Ya compartido ficticio"),
          ],
          authorized: [3],
        }),
      },
      "source",
    ),
  );
  const output = screen
    .getByRole("heading", { name: "Solo esta salida" })
    .closest("section");
  const cumulative = screen
    .getByRole("heading", { name: "Acumulado tras autorizar" })
    .closest("section");
  if (!output || !cumulative) throw new Error("Faltan las secciones de salida");
  expect(output.querySelectorAll("li")).toHaveLength(1);
  expect(cumulative.querySelectorAll("li")).toHaveLength(2);
  expect(within(output).queryByText("Ya compartido ficticio")).toBeNull();
  expect(within(cumulative).getByText("Ya compartido ficticio")).toBeTruthy();
});

it("QR: la revisión ofrece mostrar la salida como códigos", async () => {
  const { unmount } = await show(
    open({ type: "preview", preview: preview("initial") }, "source"),
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Mostrar como códigos" }),
  );
  await waitFor(() =>
    expect(sent("commit")).toEqual([
      { type: "commit", preview_id: "ticket", confirm_all: false, codes: true },
    ]),
  );
  unmount();
  await show(open({ type: "preview", preview: preview("grant") }, "source"));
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
  const { unmount } = await show(
    open({ type: "preview", preview: preview("delivery") }),
  );
  await screen.findByRole("button", { name: "Guardar y mostrar mensajes" });
  expect(
    screen.queryByRole("button", { name: "Mostrar como códigos" }),
  ).toBeNull();
  unmount();
  await show(
    open(
      {
        type: "preview",
        preview: { ...preview("initial"), all_visible: true },
      },
      "source",
    ),
  );
  const codes = await screen.findByRole<HTMLButtonElement>("button", {
    name: "Mostrar como códigos",
  });
  expect(codes.disabled).toBe(true);
  fireEvent.click(screen.getByRole("checkbox"));
  expect(codes.disabled).toBe(false);
});

it("una ampliación avisa de que no prueba identidad y se puede autorizar o denegar", async () => {
  const lines = [hidden(1), revealed(2, "A", "Contexto ficticio")];
  const { user } = await show(
    open(
      {
        type: "preview",
        preview: previewOf({
          purpose: "grant",
          lines,
          cumulative: [...lines, revealed(3, "B", "Ya compartido")],
          authorized: [2, 3],
          previously_denied: true,
          exposure: exposureOf({
            total: 3,
            shared: 2,
            private: 1,
            private_hundredths: 3333,
          }),
        }),
      },
      "source",
    ),
  );
  await screen.findByRole("heading", { name: "Compartir solo el 02" });
  await expectAccessible();
  const summary = screen.getByText("Destino ficticio").closest("p");
  expect(summary?.textContent).toBe(
    "Destinatario previsto según tu etiqueta: Destino ficticio. Posición: 02.",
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
        file: "ampliacion",
      },
      {
        type: "decide",
        preview_id: "ticket",
        approve: false,
        confirm_all: false,
      },
      { type: "cancel_preview" },
    ]),
  );
});

it("una entrega recibida se guarda sin etiqueta ni aviso de reenvío", async () => {
  const { user } = await show(
    open({
      type: "preview",
      preview: previewOf({ purpose: "delivery", label: null }),
    }),
  );
  await screen.findByRole("heading", { name: "Conservar esta entrega" });
  await expectAccessible();
  screen.getByText("Resumen verificado · sin contenido hasta guardar");
  screen.getByText("Posición: 02.");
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

it("lo autorizado lo dice la proyección: la pantalla no lo deduce de lo que el acumulado enseña", async () => {
  const lines = [revealed(2, "A", "Contexto ficticio")];
  await show(
    open(
      {
        type: "preview",
        preview: previewOf({
          purpose: "grant",
          positions: [],
          lines,
          cumulative: [...lines, revealed(3, "B", "Otro ficticio")],
          authorized: [3],
        }),
      },
      "source",
    ),
  );
  const cumulative = within(
    screen.getByRole("heading", { name: "Acumulado tras autorizar" })
      .parentElement ?? document.body,
  );
  expect(cumulative.getAllByText("Ya autorizado")).toHaveLength(1);
  expect(cumulative.getAllByText("Solo tú")).toHaveLength(1);
});

it.each([
  ["initial", "entrega"],
  ["request", "solicitud"],
  ["grant", "ampliacion"],
] as const)(
  "repetir una salida «%s» propone el nombre de su clase de archivo, no el de la entrega",
  async (output, file) => {
    // Al repetir, el propósito es el mismo para las tres: la clase de salida
    // la dice el núcleo en `output`.
    await show(
      open(
        { type: "preview", preview: previewOf({ purpose: "retry", output }) },
        "source",
      ),
    );
    fireEvent.click(
      await screen.findByRole("button", {
        name: "Confirmar y elegir dónde guardar",
      }),
    );
    await waitFor(() =>
      expect(sent("commit")).toEqual([
        { type: "commit", preview_id: "ticket", confirm_all: false, file },
      ]),
    );
  },
);

it("una salida inicial se anuncia como revisión, sin los avisos de una ampliación", async () => {
  await show(open({ type: "preview", preview: preview("initial") }, "source"));
  const heading = await screen.findByRole("heading", {
    name: "Lo que podrá leer",
  });
  // El título de una revisión es de sección, no el titular de una pantalla.
  expect(heading.className).toBe("title-section");
  screen.getByText("Revisión antes de compartir");
  expect(
    screen.queryByText("Resumen verificado · sin contenido hasta guardar"),
  ).toBeNull();
  // Ni la petición es de nadie ni se había denegado nada.
  expect(screen.queryByText(/no prueba identidad/)).toBeNull();
  expect(screen.queryByText(/Ya habías denegado/)).toBeNull();
  expect(
    screen.queryByRole("button", { name: "Denegar sin respuesta" }),
  ).toBeNull();
  // Sin informe de exposición ni tramo que el núcleo no haya enviado.
  expect(
    screen.queryByRole("region", { name: "Informe de exposición" }),
  ).toBeNull();
  expect(
    screen.queryByRole("heading", { name: "Solo esta salida" }),
  ).toBeNull();
  expect(
    screen.queryByRole("heading", { name: "Acumulado tras autorizar" }),
  ).toBeNull();
  expect(screen.queryByRole("checkbox")).toBeNull();
  screen.getByText(/Quien tenga el archivo podrá leerlo y reenviarlo/);
});

it("una ampliación que no se había denegado no dice que lo estuviera", async () => {
  await show(open({ type: "preview", preview: preview("grant") }, "source"));
  await screen.findByText(/no prueba identidad/);
  expect(screen.queryByText(/Ya habías denegado/)).toBeNull();
  screen.getByText("Revisión antes de compartir");
});
