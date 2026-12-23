// Contrato de lo que el núcleo dice a la persona. Las claves de `text.ts`
// son las de la prueba dorada `crates/desktop/tests/ipc_golden_text.rs`: una
// de más o de menos no compila (`test/coreMessages.ts`) y otra grafía, otro
// dato u otro orden no está en la dorada.
import { NOTICES, REFUSALS, REJECTIONS, WARNINGS } from "../test/coreMessages";
import { goldenText, literals } from "../test/golden";

it.each([
  ["avisos", NOTICES, "NOTICES"],
  ["motivos de fallo", REFUSALS, "REFUSALS"],
])(
  "contrato: los %s tienen las claves y los datos que emite el núcleo",
  (_, messages, constant) => {
    expect(literals).toContain(JSON.stringify(messages));
    // La dorada declara cuántos hay: ninguno repetido para cuadrar la cuenta.
    expect(goldenText).toContain(`const ${constant}: [`);
    expect(goldenText).toContain(`; ${messages.length}] = [`);
    expect(new Set(messages.map(({ key }) => key)).size).toBe(messages.length);
  },
);

it("contrato: las advertencias del importador y los rechazos del adaptador son los del núcleo", () => {
  expect(literals).toContain(JSON.stringify(WARNINGS));
  expect(literals).toContain(JSON.stringify(REJECTIONS));
});
