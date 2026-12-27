// Ayudas de las pruebas de `lint/`; ninguna regla las importa.
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";

import { ESLint } from "eslint";
import react from "eslint-plugin-react";
import tseslint from "typescript-eslint";

export const ROOT = fileURLToPath(new URL("..", import.meta.url));
export const SYNTAX = "no-restricted-syntax";
// Los mensajes, escritos aquí otra vez a propósito: son lo que lee quien incumple la regla.
export const SAYS = {
  state:
    "El estado lo decide el núcleo: usa can_exchange, cancellable, reactivable o el campo de la proyección que corresponda.",
  key: "La clave de un mensaje del núcleo solo elige su texto, en components/coreText.ts: para decidir, usa el campo de la proyección.",
  limit:
    "Los límites del núcleo llegan en `limits` o en la proyección de la pantalla.",
  page: "El tamaño de página es del núcleo: usa `has_next` o el campo que corresponda.",
  invisible:
    "Qué carácter es invisible lo define el núcleo: el texto llega ya señalado en `marked`.",
  line: "La interfaz no fabrica líneas: lo que ve cada quien lo proyecta el núcleo.",
  figure:
    "El catálogo no escribe cifras: las recibe como argumento y las interpola.",
  text: "Los textos visibles salen del catálogo ui/src/i18n/.",
  function:
    "Un catálogo no lleva funciones: escribe el texto con huecos y que lo componga `format`.",
  call: "Un catálogo no ejecuta nada: plurales, listas y cifras los compone `format`.",
  template: "Un catálogo no interpola: el dato entra por un hueco `{nombre}`.",
  import: "Un catálogo solo importa tipos: no depende de ningún código.",
};

/**
 * Lo que dice el lint de un fragmento de TSX con las reglas dadas y nada más.
 * @param {import("eslint").Linter.RulesRecord} rules
 * @param {string} code
 * @returns {Promise<string[]>} El mensaje de cada incumplimiento, en orden.
 */
export async function said(rules, code) {
  const eslint = new ESLint({
    cwd: ROOT,
    overrideConfigFile: true,
    overrideConfig: [
      {
        files: ["**/*.tsx"],
        languageOptions: {
          parser: tseslint.parser,
          parserOptions: { ecmaFeatures: { jsx: true } },
        },
        plugins: { react, "@typescript-eslint": tseslint.plugin },
        rules,
      },
    ],
  });
  const [result] = await eslint.lintText(code, { filePath: "muestra.tsx" });
  assert.equal(result.fatalErrorCount, 0, code);
  return result.messages.map((message) => {
    assert.equal(message.severity, 2, "Estas reglas son errores, no avisos");
    return message.message;
  });
}

/**
 * @param {{ selector: string, message: string }[]} list
 * @returns {import("eslint").Linter.RulesRecord}
 */
export const syntax = (list) => ({ [SYNTAX]: ["error", ...list] });

/**
 * Reglas que la configuración real del repositorio aplica a un archivo, exista o no.
 * @param {string} file Ruta desde la raíz.
 */
export async function applied(file) {
  const eslint = new ESLint({ cwd: ROOT });
  const { rules } = await eslint.calculateConfigForFile(file);
  return rules;
}
