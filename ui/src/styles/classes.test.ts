import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

/** Clases que aparecen en algún selector de la hoja, con o sin contexto. */
function classes(sheet: string): Set<string> {
  const css = readFileSync(join(import.meta.dirname, sheet), "utf8");
  const selectors = css
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/\{[^{}]*\}/g, "{}");
  return new Set(
    [...selectors.matchAll(/\.([a-z][\w-]*)/g)].flatMap(([, name]) =>
      name === undefined ? [] : [name],
    ),
  );
}

// jsdom no maqueta: una clase de pantalla con el mismo nombre que una de
// componente (el QR y el código de un carácter señalado fueron `.code`) le
// impone su caja sin que ninguna prueba de comportamiento lo note.
it("ninguna clase de pantalla comparte nombre con una de componente", () => {
  const components = classes("components.css");
  const screens = classes("screens.css");
  expect(components.size).toBeGreaterThan(0);
  expect(screens.size).toBeGreaterThan(0);
  const shared = [...screens].filter((name) => components.has(name));
  expect(shared).toEqual([]);
});
