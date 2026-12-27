// Hallazgos: lo escrito para un expediente, un archivo o un destinatario
// aparecía en el siguiente, y un extremo del tramo no se podía vaciar. Aquí
// se recorre la aplicación como lo haría la persona.
import { fireEvent, screen } from "@testing-library/react";
import {
  casesOf,
  caseOf,
  importOf,
  openView,
  project,
  requested,
  revealed,
  show,
  viewOf,
} from "../test/harness";

const field = (name: string | RegExp) =>
  screen.getByLabelText<HTMLInputElement>(name);
const cases = openView(casesOf(), "source");
const imported = (total: number) =>
  openView(importOf({ total, bounds: { first: 1, last: total } }), "source");
const draft = openView(
  { type: "draft", lines: [revealed(1, "A", "Texto ficticio")] },
  "source",
);
const fileOf = (receipt_id: string) =>
  openView({ type: "case", case: caseOf({ receipt_id }) });

it("formularios: el identificador escrito en un expediente no aparece en otro", async () => {
  const { user } = await show(fileOf("RECIBO_A"));
  await user.type(field(/Identificador recibido/), "identificador de A");
  await project(fileOf("RECIBO_B"));
  expect(field(/Identificador recibido/).value).toBe("");
});

it("formularios: el identificador escrito sigue ahí mientras el expediente es el mismo", async () => {
  const { user } = await show(fileOf("RECIBO_A"));
  await user.type(field(/Identificador recibido/), "identificador de A");
  await project({ ...fileOf("RECIBO_A"), notice: { key: "vault_open" } });
  expect(field(/Identificador recibido/).value).toBe("identificador de A");
});

it("formularios: el tramo escrito para un archivo no aparece en el siguiente", async () => {
  const { user } = await show(imported(9));
  await user.clear(field("Primer registro"));
  await user.type(field("Primer registro"), "4");
  await user.clear(field(/Último registro/));
  await user.type(field(/Último registro/), "9");
  await project(cases);
  await project(imported(3));
  expect(field("Primer registro").value).toBe("1");
  expect(field(/Último registro/).value).toBe("1");
});

it("formularios: el tramo escrito no sobrevive al bloqueo", async () => {
  const { user } = await show(imported(9));
  await user.clear(field("Primer registro"));
  await user.type(field("Primer registro"), "4");
  await project(
    viewOf({ mode: "source", screen: { type: "unlock", exists: true } }),
  );
  await project(imported(9));
  expect(field("Primer registro").value).toBe("1");
});

it("formularios: el tramo escrito sigue ahí al volver de su revisión", async () => {
  const { user } = await show(imported(9));
  await user.clear(field("Primer registro"));
  await user.type(field("Primer registro"), "4");
  await project(openView({ type: "range", lines: [], warnings: [] }, "source"));
  await project(imported(9));
  expect(field("Primer registro").value).toBe("4");
});

it("formularios: la etiqueta de un destinatario no pasa al borrador del siguiente", async () => {
  const { user } = await show(draft);
  await user.type(field("Etiqueta privada del destinatario"), "Redacción A");
  await project(fileOf("RECIBO_A"));
  await project(draft);
  expect(field("Etiqueta privada del destinatario").value).toBe("");
});

it("tramo: un extremo se puede vaciar para escribir otro registro", async () => {
  const { user } = await show(imported(9));
  const first = field("Primer registro");
  await user.clear(first);
  expect(first.value).toBe("");
  await user.type(first, "5");
  expect(first.value).toBe("5");
  await user.clear(field(/Último registro/));
  await user.type(field(/Último registro/), "7");
  await user.click(
    screen.getByRole("button", { name: "Revisar tramo continuo" }),
  );
  expect(requested().at(-1)).toEqual({
    type: "prepare_range",
    start: 5,
    end: 7,
  });
});

it("tramo: con un extremo vacío no se pide ninguna revisión", async () => {
  const { user } = await show(imported(9));
  await user.clear(field("Primer registro"));
  fireEvent.submit(
    screen.getByRole("button", { name: "Revisar tramo continuo" }),
  );
  expect(requested()).toEqual([]);
  expect(field("Primer registro").value).toBe("");
});

it("tramo: un extremo que no es un registro entero tampoco pide ninguna revisión", async () => {
  await show(imported(9));
  // Un campo numérico admite decimales y exponentes: un registro, no.
  for (const text of ["1.5", "1e400", " "]) {
    fireEvent.change(field("Primer registro"), { target: { value: text } });
    fireEvent.submit(
      screen.getByRole("button", { name: "Revisar tramo continuo" }),
    );
  }
  expect(requested()).toEqual([]);
  fireEvent.change(field("Primer registro"), { target: { value: "2" } });
  fireEvent.change(field(/Último registro/), { target: { value: "3" } });
  fireEvent.submit(
    screen.getByRole("button", { name: "Revisar tramo continuo" }),
  );
  expect(requested()).toEqual([{ type: "prepare_range", start: 2, end: 3 }]);
});
