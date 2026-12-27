// El diálogo de la frase de coacción, solo: lo que hace con sus campos y con
// el foco sin que la aplicación lo cierre por él.
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Refusal } from "../ipc/text";
import { settled, viewOf } from "../test/harness";
import { DuressDialog } from "./DuressDialog";

const CURRENT = "Tu frase actual de este almacén";
const PHRASE = "Frase de coacción (distinta de la tuya)";
const CONFIRMATION = "Repite la frase de coacción";
const field = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
const written = () =>
  [CURRENT, PHRASE, CONFIRMATION].map((label) => field(label).value);

/** El diálogo con un núcleo que responde, y con el motivo que proyecta. */
function mount(refusal: Refusal | null, answered = true) {
  const onClose = vi.fn();
  const onSave = vi.fn(() => Promise.resolve(answered));
  render(
    <DuressDialog
      limits={viewOf().limits}
      refusal={refusal}
      onSave={onSave}
      onClear={vi.fn()}
      onClose={onClose}
    />,
  );
  return { onClose, onSave, user: userEvent.setup() };
}

async function typeAll(user: ReturnType<typeof userEvent.setup>) {
  await user.type(field(CURRENT), "frase real sintética");
  await user.type(field(PHRASE), "frase de coacción sintética");
  await user.type(field(CONFIRMATION), "frase de coacción sintética");
}

it("coacción: al guardarse vacía sus campos en el acto, sin esperar a que lo cierren", async () => {
  const { onClose, onSave, user } = mount(null);
  await typeAll(user);
  // Guardado, el formulario sigue ocupado hasta que lo retiren: no se espera
  // a que deje de estarlo.
  fireEvent.submit(field(CURRENT));
  await settled();
  expect(onClose).toHaveBeenCalledOnce();
  expect(onSave).toHaveBeenCalledExactlyOnceWith({
    type: "set_duress",
    current: "frase real sintética",
    phrase: "frase de coacción sintética",
    confirmation: "frase de coacción sintética",
  });
  // Quien lo abrió aún no lo ha retirado, y ya no queda ninguna frase.
  expect(written()).toEqual(["", "", ""]);
  expect(document.body.innerHTML).not.toContain("sintética");
});

it("coacción: tras un rechazo el foco vuelve una vez a la frase del almacén, no cada vez que se escribe", async () => {
  const { user } = mount({ key: "duress_current" });
  await typeAll(user);
  await user.keyboard("{Enter}");
  await screen.findByRole("alert");
  expect(document.activeElement).toBe(field(CURRENT));
  // Se puede seguir escribiendo en otro campo sin que el foco se lo lleve.
  await user.click(field(CONFIRMATION));
  await user.keyboard("xy");
  expect(document.activeElement).toBe(field(CONFIRMATION));
  expect(field(CONFIRMATION).value).toBe("frase de coacción sintéticaxy");
  expect(field(CURRENT).value).toBe("");
});

it("coacción: si el núcleo no responde, el foco vuelve también a la frase del almacén, y otra vez si se repite", async () => {
  const { onClose, user } = mount(null, false);
  for (let attempt = 0; attempt < 2; attempt++) {
    await typeAll(user);
    expect(document.activeElement).toBe(field(CONFIRMATION));
    await user.keyboard("{Enter}");
    await screen.findByRole("alert");
    expect(written()).toEqual(["", "", ""]);
    expect(document.activeElement).toBe(field(CURRENT));
  }
  expect(onClose).not.toHaveBeenCalled();
});

it("coacción: explica para qué sirve, lo que destruye y que no dice si ya hay una, en ese orden", () => {
  mount(null);
  const said = Array.from(
    screen.getByRole("dialog").querySelectorAll("p"),
    (text) => text.textContent.slice(0, 30),
  );
  expect(said).toEqual([
    "Es una segunda frase para cuan",
    "No hay aviso ni marcha atrás: ",
    "La aplicación no indica si ya ",
  ]);
});

it("coacción: mientras espera al núcleo, el formulario se anuncia ocupado", async () => {
  const onSave = vi.fn(() => new Promise<boolean>(() => undefined));
  render(
    <DuressDialog
      limits={viewOf().limits}
      refusal={null}
      onSave={onSave}
      onClear={vi.fn()}
      onClose={vi.fn()}
    />,
  );
  const form = field(CURRENT).closest("form");
  expect(form?.getAttribute("aria-busy")).toBe("false");
  fireEvent.submit(field(CURRENT));
  await settled();
  expect(form?.getAttribute("aria-busy")).toBe("true");
  expect(onSave).toHaveBeenCalledOnce();
});

it("coacción: ningún campo de frase se autocompleta, se corrige ni se deja en blanco", () => {
  mount(null);
  for (const label of [CURRENT, PHRASE, CONFIRMATION]) {
    const input = field(label);
    expect(input.type).toBe("password");
    expect(input.getAttribute("autocomplete")).toBe("off");
    expect(input.getAttribute("spellcheck")).toBe("false");
    expect(input.required).toBe(true);
    expect(input.minLength).toBe(viewOf().limits.phrase_min_chars);
  }
});
