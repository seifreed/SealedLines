// Contrato de lo que el núcleo dice a la persona. Las claves de `text.ts`,
// con sus datos de muestra y en su orden, son las de la dorada compartida
// `crates/desktop/tests/golden/text.json`, que la prueba
// `crates/desktop/tests/ipc_golden_text.rs` afirma que el núcleo escribe.
// Una clave de más o de menos en `text.ts` no compila
// (`test/coreMessages.ts`); otra grafía, otro dato u otro orden no es la
// dorada.
import { NOTICES, REFUSALS, REJECTIONS, WARNINGS } from "../test/coreMessages";
import { golden } from "../test/golden";

it("contrato: avisos, motivos, advertencias y rechazos son los que escribe el núcleo", () => {
  expect({
    notices: NOTICES,
    refusals: REFUSALS,
    import_warnings: WARNINGS,
    rejections: REJECTIONS,
  }).toEqual(golden.text);
});

it.each([
  ["avisos", NOTICES],
  ["motivos de fallo", REFUSALS],
  ["rechazos del adaptador", REJECTIONS],
])("contrato: los %s no repiten ninguna clave", (_, messages) => {
  expect(new Set(messages.map(({ key }) => key)).size).toBe(messages.length);
});
