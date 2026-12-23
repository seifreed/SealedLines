import { screen } from "@testing-library/react";
import { core, importOf, openView, sent, show } from "./harness";

it("arnés: un gesto no termina hasta que la pantalla vuelve a admitir gestos", async () => {
  const { user } = await show(openView(importOf({ has_next: true }), "source"));
  // El núcleo tarda: responde varias vueltas del bucle de eventos después,
  // con los controles deshabilitados mientras tanto.
  core.latency = () =>
    new Promise((resolve) => setImmediate(() => setImmediate(resolve)));
  await user.click(screen.getByRole("button", { name: "Siguiente" }));
  expect(screen.getByRole("main").getAttribute("aria-busy")).toBe("false");
  // El gesto siguiente encuentra el botón habilitado y no se pierde.
  await user.click(screen.getByRole("button", { name: "Siguiente" }));
  expect(sent("review_page")).toHaveLength(2);
});
