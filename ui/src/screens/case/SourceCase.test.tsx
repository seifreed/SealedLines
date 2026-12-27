import { act, screen, waitFor, within } from "@testing-library/react";
import {
  caseOf,
  casesOf,
  expectAccessible,
  hidden,
  openView as open,
  requested,
  revealed,
  show,
  project,
} from "../../test/harness";

const sourceCase = caseOf({
  label: "Redacción A",
  lines: [
    revealed(1, "A", "Privado ficticio"),
    revealed(2, "B", "Autorizado ficticio"),
  ],
  authorized: [2],
  // Lo que ve quien recibe lo calcula el núcleo: la interfaz solo lo pinta.
  recipient: [hidden(1), revealed(2, "B", "Autorizado ficticio")],
  comparison: null,
  can_share_again: true,
  operations: [
    { name: "initial", kind: "initial", written: true, retryable: true },
    { name: "op-7", kind: "grant", written: false, retryable: true },
  ],
  requestable: [],
});

function clipboard(writeText: (text: string) => Promise<void>) {
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });
}
afterEach(() => {
  Reflect.deleteProperty(navigator, "clipboard");
});

it("fuente: ve el tramo completo, lo ya autorizado como lo verá quien recibe y no coteja nada", async () => {
  const { user } = await show(
    open({ type: "case", case: sourceCase }, "source"),
  );
  await screen.findByRole("heading", { name: "Redacción A" });
  await expectAccessible();
  screen.getByText("Solo tú · expediente de fuente");
  screen.getByRole("heading", { name: "Solo tú: tramo completo" });
  expect(
    screen.queryByRole("region", { name: "Estado del cotejo" }),
  ).toBeNull();
  expect(
    screen.queryByRole("button", { name: "Pedir este mensaje" }),
  ).toBeNull();
  screen.getByText(
    "1 de 2 posiciones. La escritura local no confirma recepción.",
  );
  const authorized = screen.getByRole("list", { name: "Acumulado autorizado" });
  expect(within(authorized).getByText("Mensaje privado")).toBeTruthy();
  expect(within(authorized).queryByText("Privado ficticio")).toBeNull();
  expect(within(authorized).getByText("Autorizado ficticio")).toBeTruthy();
  const full = screen.getByRole("list", { name: "Mensajes" });
  expect(within(full).getByText("Solo tú")).toBeTruthy();
  expect(within(full).getByText("Ya autorizado")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Abrir petición" }));
  await user.click(screen.getByRole("button", { name: "Leer con la cámara" }));
  await user.click(
    screen.getByRole("button", { name: "Compartir con otra persona" }),
  );
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "choose_exchange", filter: "Archivo SealedLines" },
      { type: "scan_start" },
      { type: "share_again" },
    ]),
  );
});

it("salidas: cada una dice si se escribió y se puede repetir; sin salidas se indica", async () => {
  const { user } = await show(
    open({ type: "case", case: sourceCase }, "source"),
  );
  await screen.findByText("Entrega inicial · Escrita localmente");
  screen.getByText("Operación op-7 · Pendiente de reintento");
  const retry = screen.getAllByRole("button", {
    name: "Revisar y repetir exportación",
  });
  await user.click(retry[1] ?? document.body);
  await waitFor(() =>
    expect(requested()).toEqual([{ type: "retry", operation: "op-7" }]),
  );
  await project(
    open(
      {
        type: "case",
        case: caseOf({
          // Solo se ofrece repetir lo que el núcleo dice que aceptaría.
          operations: [
            {
              name: "initial",
              kind: "initial",
              written: false,
              retryable: false,
            },
            { name: "op-8", kind: "grant", written: true, retryable: true },
          ],
        }),
      },
      "source",
    ),
  );
  await screen.findByText("Entrega inicial · Pendiente de reintento");
  screen.getByText("Operación op-8 · Escrita localmente");
  expect(
    screen.getAllByRole("button", { name: "Revisar y repetir exportación" }),
  ).toHaveLength(1);
  await project(open({ type: "case", case: caseOf() }));
  await screen.findByText("No hay archivos propios que recuperar.");
  screen.getByRole("heading", { name: "Entrega conservada" });
});

it("eliminar el expediente exige confirmación y avisa de lo que no se puede retirar", async () => {
  const { user } = await show(
    open({ type: "case", case: sourceCase }, "source"),
  );
  await user.click(
    await screen.findByRole("button", { name: "Eliminar expediente local" }),
  );
  const dialog = screen.getByRole("dialog", {
    name: "Eliminar expediente local",
  });
  expect(dialog.textContent).toContain(
    "No se pueden retirar copias ya compartidas. Si eliminas el expediente de fuente, no podrás ampliarlo.",
  );
  expect(requested()).toEqual([]);
  await user.click(within(dialog).getByRole("button", { name: "Confirmar" }));
  await waitFor(() =>
    expect(requested()).toEqual([{ type: "delete", confirmed: true }]),
  );
});

it("la confirmación de eliminar se cierra al cambiar de pantalla", async () => {
  const { user } = await show(
    open({ type: "case", case: sourceCase }, "source"),
  );
  await user.click(
    await screen.findByRole("button", { name: "Eliminar expediente local" }),
  );
  screen.getByRole("dialog", { name: "Eliminar expediente local" });
  await project(open(casesOf(), "source"));
  await screen.findByRole("heading", { name: "Tus expedientes" });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("el identificador completo se copia; si el sistema lo impide, se explica cómo hacerlo a mano", async () => {
  const { user } = await show(
    open({ type: "case", case: sourceCase }, "source"),
  );
  await user.click(await screen.findByText("Qué se ha comprobado"));
  expect(
    screen.getByLabelText<HTMLTextAreaElement>("Identificador completo").value,
  ).toBe("RECIBO_FICTICIO");
  const copied = vi.fn(() => Promise.resolve());
  clipboard(copied);
  const copy = screen.getByRole("button", { name: "Copiar identificador" });
  const announced = () =>
    screen
      .getAllByRole("status")
      .map((status) => status.textContent)
      .filter(Boolean);
  expect(announced()).toEqual([]);
  await user.click(copy);
  expect(copied).toHaveBeenCalledExactlyOnceWith("RECIBO_FICTICIO");
  expect(screen.queryByRole("alert")).toBeNull();
  // Copiar no cambia nada a la vista: se anuncia a quien no la ve.
  await waitFor(() => expect(announced()).toEqual(["Identificador copiado."]));
  clipboard(() => Promise.reject(new Error("Fallo ficticio")));
  await user.click(copy);
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Selecciona el identificador y cópialo con el teclado.",
  );
  // Y un fallo retira el anuncio de la copia anterior.
  expect(announced()).toEqual([]);
  // Si al repetirlo sale bien, el fallo deja de leerse y se anuncia la copia.
  clipboard(() => Promise.resolve());
  await user.click(copy);
  await waitFor(() => expect(announced()).toEqual(["Identificador copiado."]));
  expect(screen.queryByRole("alert")).toBeNull();
});

it("el anuncio de la copia y el desplegable son de su expediente: al abrir otro no siguen ahí", async () => {
  const { user } = await show(
    open({ type: "case", case: sourceCase }, "source"),
  );
  const details = () =>
    screen.getByText("Qué se ha comprobado").closest("details");
  await user.click(await screen.findByText("Qué se ha comprobado"));
  expect(details()?.open).toBe(true);
  clipboard(() => Promise.resolve());
  await user.click(
    screen.getByRole("button", { name: "Copiar identificador" }),
  );
  await screen.findByText("Identificador copiado.");
  await project(
    open(
      {
        type: "case",
        case: { ...sourceCase, receipt_id: "OTRO_RECIBO_FICTICIO" },
      },
      "source",
    ),
  );
  expect(
    screen.getByLabelText<HTMLTextAreaElement>("Identificador completo").value,
  ).toBe("OTRO_RECIBO_FICTICIO");
  expect(screen.queryByText("Identificador copiado.")).toBeNull();
  expect(details()?.open).toBe(false);
});

it("fuente: compartir de nuevo se ofrece si el núcleo lo admite, no por el modo", async () => {
  await show(
    open(
      { type: "case", case: { ...sourceCase, can_share_again: false } },
      "source",
    ),
  );
  // Los rótulos siguen siendo los de la fuente.
  await screen.findByRole("heading", { name: "Solo tú: tramo completo" });
  expect(
    screen.queryByRole("button", { name: "Compartir con otra persona" }),
  ).toBeNull();
  expect(
    screen.queryByRole("list", { name: "Acumulado autorizado" }),
  ).toBeNull();
  // Y sin nada que pedir no hay opciones de petición.
  expect(
    screen.queryByRole("button", { name: "Pedir este mensaje" }),
  ).toBeNull();
});

it("fuente: lo que ve quien recibe es lo que proyecta el núcleo, no una cuenta de la interfaz", async () => {
  // Autorizado el 02, pero el núcleo dice que quien recibe aún no ve nada.
  await show(
    open(
      {
        type: "case",
        case: { ...sourceCase, recipient: [hidden(1), hidden(2)] },
      },
      "source",
    ),
  );
  const shown = await screen.findByRole("list", {
    name: "Acumulado autorizado",
  });
  expect(shown.textContent).toBe(
    "01Posición 1Mensaje privado02Posición 2Mensaje privado",
  );
});

it("copiar: un fallo que llega cuando el expediente ya no está a la vista no se anuncia en otra pantalla", async () => {
  let fail: (reason: unknown) => void = () => undefined;
  const { user } = await show(
    open({ type: "case", case: sourceCase }, "source"),
  );
  // Después de montar: el teclado ficticio pone su propio portapapeles.
  clipboard(
    () =>
      new Promise<void>((_, reject) => {
        fail = reject;
      }),
  );
  await user.click(
    screen.getByRole("button", { name: "Copiar identificador" }),
  );
  await project(open(casesOf(), "source"));
  await act(async () => {
    fail(new Error("Fallo ficticio"));
    await Promise.resolve();
  });
  expect(screen.queryByRole("alert")).toBeNull();
});
