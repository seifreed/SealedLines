import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import axe from "axe-core";
import { App } from "../App";
import { core as state } from "../test/harness";

it("inicio ofrece ambos modos y ejemplo ficticio", async () => {
  render(<App />);
  await screen.findByText("Da el contexto.", { exact: false });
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
  render(<App />);
  await screen.findByRole("button", { name: "Preparar una entrega" });
  const result = await axe.run(document.body, {
    rules: { "color-contrast": { enabled: false } },
  });
  expect(result.violations.map((v) => v.id)).toEqual([]);
});

it("inicio: el otro modo y el ejemplo se piden al núcleo; el titular ocupa dos líneas", async () => {
  render(<App />);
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
      { type: "demo" },
    ]),
  );
});
