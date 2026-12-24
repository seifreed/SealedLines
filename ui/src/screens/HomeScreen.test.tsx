import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expectAccessible, core as state, show } from "../test/harness";

it("inicio ofrece ambos modos y ejemplo ficticio", async () => {
  await show();
  await screen.findByText("Da el contexto.", { exact: false });
  screen.getByRole("button", { name: "Comprobar una entrega" });
  fireEvent.click(screen.getByRole("button", { name: "Preparar una entrega" }));
  await waitFor(() =>
    expect(state.actions).toContainEqual({
      type: "select_mode",
      mode: "source",
    }),
  );
  expect(
    screen.getByRole("button", {
      name: "Probar con una conversación ficticia",
    }),
  ).toBeTruthy();
});

it("V24: estructura accesible automática de la pantalla inicial", async () => {
  await show();
  await screen.findByRole("button", { name: "Preparar una entrega" });
  await expectAccessible();
});

it("inicio: el otro modo y el ejemplo se piden al núcleo; el titular ocupa dos líneas", async () => {
  await show();
  const title = await screen.findByRole("heading", { level: 1 });
  expect(title.textContent).toBe("Da el contexto.Conserva tu intimidad.");
  expect(title.querySelector("br")).not.toBeNull();
  fireEvent.click(
    screen.getByRole("button", { name: "Comprobar una entrega" }),
  );
  fireEvent.click(
    screen.getByRole("button", {
      name: "Probar con una conversación ficticia",
    }),
  );
  await waitFor(() =>
    expect(state.actions.filter((a) => a.type !== "status")).toEqual([
      { type: "select_mode", mode: "viewer" },
      {
        type: "demo",
        label: "Ejemplo ficticio",
        other_label: "Otro destinatario ficticio",
        texts: [
          "La cita es el martes.",
          "Voy a denunciar el vertido.",
          "Si haces eso, no vuelvas mañana.",
        ],
      },
    ]),
  );
});

it("inicio: cada modo se llama por su título y se describe con su detalle", async () => {
  await show();
  for (const [name, detail] of [
    ["Preparar una entrega", "Importa, revisa y decide qué compartir."],
    ["Comprobar una entrega", "Conserva el recibo y pide contexto."],
  ] as const) {
    const button = screen.getByRole("button", { name });
    expect(button.getAttribute("aria-label")).toBeNull();
    const described = button.getAttribute("aria-describedby") ?? "";
    expect(document.getElementById(described)?.textContent).toBe(detail);
    expect(button.textContent).toBe(name + detail);
  }
});
