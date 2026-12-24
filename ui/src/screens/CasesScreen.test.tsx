import { screen, waitFor } from "@testing-library/react";
import {
  casesOf,
  expectAccessible,
  openView,
  requested,
  show,
} from "../test/harness";

const cases = Array.from({ length: 100 }, (_, index) => ({
  id: `expediente-${index}`,
  label: `Etiqueta ficticia ${index}`,
  short_id: `exp-${index}`,
}));

it("expedientes: la fuente importa, abre peticiones y pagina; cada expediente se abre por su identificador", async () => {
  const { user } = await show(
    openView(
      casesOf({ page: 1, cases, has_next: true, can_import: true }),
      "source",
    ),
  );
  await screen.findByRole("heading", { name: "Tus expedientes" });
  screen.getByText("Página 2");
  await user.click(
    screen.getByRole("button", { name: "Importar conversación" }),
  );
  await user.click(screen.getByRole("button", { name: "Abrir petición" }));
  await user.click(screen.getByRole("button", { name: "Leer con la cámara" }));
  await user.click(
    screen.getByRole("button", { name: /Etiqueta ficticia 7expediente-7/ }),
  );
  await user.click(screen.getByRole("button", { name: "Página siguiente" }));
  await user.click(screen.getByRole("button", { name: "Página anterior" }));
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "import", filter: "Conversación exportada" },
      { type: "choose_exchange", filter: "Archivo SealedLines" },
      { type: "scan_start" },
      { type: "open_case", id: "expediente-7" },
      { type: "list", page: 2 },
      { type: "list", page: 0 },
    ]),
  );
});

it("expedientes: quien comprueba no importa y una lista vacía lo dice", async () => {
  await show(openView(casesOf()));
  await screen.findByText("No hay expedientes en esta página.");
  await expectAccessible();
  expect(
    screen.queryByRole("button", { name: "Importar conversación" }),
  ).toBeNull();
  screen.getByRole("button", { name: "Abrir entrega o ampliación" });
  for (const name of ["Página anterior", "Página siguiente"])
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name }).disabled,
    ).toBe(true);
});

it("expedientes: importar se ofrece si el núcleo lo admite, no por el modo", async () => {
  // El modo solo elige rótulos: sin el permiso, la fuente no ve el botón.
  await show(openView(casesOf(), "source"));
  await screen.findByRole("button", { name: "Abrir petición" });
  expect(
    screen.queryByRole("button", { name: "Importar conversación" }),
  ).toBeNull();
});

it("expedientes: la lista con expedientes es accesible", async () => {
  await show(openView(casesOf({ cases: cases.slice(0, 3) })));
  await screen.findByText("expediente-2");
  await expectAccessible();
});

it("expedientes: una página llena sin otra detrás no ofrece avanzar; lo dice el núcleo", async () => {
  await show(openView(casesOf({ cases })));
  await screen.findByText("expediente-99");
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: "Página siguiente" })
      .disabled,
  ).toBe(true);
});
