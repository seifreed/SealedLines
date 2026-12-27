import { screen, waitFor } from "@testing-library/react";
import {
  expectAccessible,
  requested,
  show,
  viewOf,
  project,
} from "../test/harness";

const unlock = (exists: boolean) =>
  viewOf({ mode: "source", screen: { type: "unlock", exists } });

it("almacén nuevo: pide la frase dos veces, la envía y no la retiene", async () => {
  const { user } = await show(unlock(false));
  await screen.findByRole("heading", { name: "Crear almacén cifrado" });
  await expectAccessible();
  screen.getByText(
    "Usa una frase larga y única: al menos 15 caracteres y como máximo 512 bytes. No hay recuperación remota. Las copias enviadas son legibles para quien las recibe.",
  );
  const phrase = screen.getByLabelText<HTMLInputElement>("Frase del almacén");
  const repeat = screen.getByLabelText<HTMLInputElement>("Repite la frase");
  expect([phrase.type, phrase.minLength, phrase.required]).toEqual([
    "password",
    15,
    true,
  ]);
  await user.type(phrase, "frase sintética larga");
  await user.type(repeat, "frase sintética distinta");
  await user.click(screen.getByRole("button", { name: "Crear almacén" }));
  await waitFor(() =>
    expect(requested()).toEqual([
      {
        type: "unlock",
        phrase: "frase sintética larga",
        confirmation: "frase sintética distinta",
      },
    ]),
  );
  // El núcleo responde con la misma pantalla: los campos ya están vacíos.
  expect([phrase.value, repeat.value]).toEqual(["", ""]);
  expect(document.body.innerHTML).not.toContain("sintética");
});

it("almacén existente: una sola frase y sin confirmación", async () => {
  const { user } = await show(unlock(true));
  await screen.findByRole("heading", { name: "Desbloquear almacén" });
  await expectAccessible();
  expect(screen.queryByLabelText("Repite la frase")).toBeNull();
  await user.type(
    screen.getByLabelText("Frase del almacén"),
    "frase sintética larga{Enter}",
  );
  await waitFor(() =>
    expect(requested()).toEqual([
      { type: "unlock", phrase: "frase sintética larga", confirmation: null },
    ]),
  );
});

it("almacén: una frase escrita y no enviada se borra al salir del modo", async () => {
  const { user } = await show(unlock(true));
  await user.type(
    await screen.findByLabelText("Frase del almacén"),
    "frase sintética larga",
  );
  await project(viewOf());
  await screen.findByRole("button", { name: "Preparar una entrega" });
  await project({ ...unlock(true), mode: "viewer" });
  expect(
    (await screen.findByLabelText<HTMLInputElement>("Frase del almacén")).value,
  ).toBe("");
});

it("almacén: los límites de la frase son los del núcleo y se escriben como las demás cifras", async () => {
  const limits = {
    ...viewOf().limits,
    phrase_min_chars: 1_500,
    phrase_max_bytes: 65_536,
  };
  await show({ ...unlock(false), limits });
  await screen.findByText(
    /al menos 1 500 caracteres y como máximo 65 536 bytes/,
  );
});
