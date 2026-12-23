// Reglas de calidad de la interfaz y de los guiones del repositorio.
//
// El analizador vive en `lint/` con su propio TypeScript 6: `typescript-eslint`
// todavía no admite el compilador de TypeScript 7 que usa el proyecto. El
// motivo y las pruebas están en docs/decisions/0016-lint-y-tipos-estrictos.md.
import { fileURLToPath } from "node:url";

import js from "@eslint/js";
import jsxA11y from "eslint-plugin-jsx-a11y";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

// `pathname` da «/D:/…» en Windows; fileURLToPath devuelve la ruta nativa.
const root = fileURLToPath(new URL("..", import.meta.url));
const UI = ["ui/src/**/*.{ts,tsx}", "vite.config.ts"];
const LEGACY = ["ui/src/*.{ts,tsx}"];
const TESTS = ["ui/src/**/*.test.{ts,tsx}", "ui/src/test/**"];
const SCRIPTS = ["verify/**/*.mjs", "scripts/**/*.mjs", "lint/**/*.{js,mjs}"];
const SCRIPT_TESTS = [
  "verify/**/*.test.mjs",
  "verify/test/**",
  "scripts/**/*.test.mjs",
];

/**
 * Reglas objetivo que las pantallas aún sin partir no cumplen. Avisan en lugar
 * de fallar hasta que el paquete que las corrige las retire de esta lista.
 * No se desactivan ni se silencian en el código.
 */
const PENDING = [
  "@typescript-eslint/no-empty-function",
  "@typescript-eslint/no-misused-spread",
  "@typescript-eslint/no-non-null-assertion",
  "@typescript-eslint/no-this-alias",
  "@typescript-eslint/no-unnecessary-condition",
  "@typescript-eslint/no-unnecessary-type-assertion",
  "@typescript-eslint/prefer-optional-chain",
  "@typescript-eslint/require-await",
  "@typescript-eslint/unbound-method",
  "complexity",
  "max-lines",
  "max-lines-per-function",
  "no-nested-ternary",
  "react-hooks/set-state-in-effect",
];

const limits = {
  complexity: ["error", 10],
  "max-depth": ["error", 3],
  "max-params": ["error", 4],
  "max-lines": [
    "error",
    { max: 250, skipBlankLines: true, skipComments: true },
  ],
  "max-lines-per-function": [
    "error",
    { max: 80, skipBlankLines: true, skipComments: true },
  ],
  "no-nested-ternary": "error",
  "one-var": ["error", "never"],
};

// Se carga aquí, y no con los demás `import`, para que este bloque de la
// interfaz se pueda editar sin tocar la cabecera del archivo.
const { default: react } = await import("eslint-plugin-react");
/** Atributos cuyo valor lee una persona o un lector de pantalla. */
const TEXT_PROPS =
  "/^(aria-label|aria-description|placeholder|title|alt|label)$/";
/** Una cadena escrita en el código, con comillas o como plantilla. */
const STRING = ":matches(Literal[raw=/^[\"']/], TemplateLiteral)";

export default tseslint.config(
  {
    ignores: ["ui/dist/**", "**/node_modules/**", "target/**", "src-tauri/**"],
  },
  {
    files: UI,
    extends: [
      js.configs.recommended,
      tseslint.configs.strictTypeChecked,
      tseslint.configs.stylisticTypeChecked,
      reactHooks.configs.flat.recommended,
      jsxA11y.flatConfigs.strict,
    ],
    languageOptions: {
      globals: globals.browser,
      parserOptions: { projectService: true, tsconfigRootDir: root },
    },
    rules: {
      ...limits,
      "@typescript-eslint/no-non-null-assertion": "error",
      "@typescript-eslint/no-explicit-any": "error",
      "@typescript-eslint/consistent-type-imports": "error",
      "@typescript-eslint/switch-exhaustiveness-check": "error",
      // `onClick={() => send(acción)}` es la forma habitual de un manejador.
      "@typescript-eslint/no-confusing-void-expression": [
        "error",
        { ignoreArrowShorthand: true },
      ],
      // Las posiciones y los recuentos son números y se pintan tal cual.
      "@typescript-eslint/restrict-template-expressions": [
        "error",
        { allowNumber: true },
      ],
      // La API de Tauri solo se toca desde la capa `ui/src/ipc/`.
      "no-restricted-imports": [
        "error",
        {
          patterns: [
            {
              group: ["@tauri-apps/*"],
              message: "Usa la capa ui/src/ipc/ en lugar de la API de Tauri.",
            },
          ],
        },
      ],
    },
  },
  {
    files: ["ui/src/**/*.tsx"],
    rules: {
      "max-lines-per-function": [
        "error",
        { max: 120, skipBlankLines: true, skipComments: true },
      ],
    },
  },
  {
    files: TESTS,
    rules: {
      "max-lines": [
        "error",
        { max: 400, skipBlankLines: true, skipComments: true },
      ],
      "max-lines-per-function": "off",
      // El núcleo rechaza con un texto, no con un `Error`: se simula tal cual.
      "@typescript-eslint/prefer-promise-reject-errors": [
        "error",
        { allowThrowingUnknown: true },
      ],
    },
  },
  {
    // Solo los archivos que quedan en la raíz de `ui/src`: las capas nuevas
    // (`ipc/`, `state/`, `components/`, `lib/`, `test/`) ya cumplen todo.
    files: LEGACY,
    rules: Object.fromEntries(PENDING.map((name) => [name, "warn"])),
  },
  {
    // Ningún texto visible se escribe en una pantalla o en un componente:
    // todos salen del catálogo `ui/src/i18n/`.
    files: ["ui/src/screens/**/*.tsx", "ui/src/components/**/*.tsx"],
    ignores: TESTS,
    plugins: { react },
    rules: {
      "react/jsx-no-literals": [
        "error",
        { noStrings: true, ignoreProps: true },
      ],
      "no-restricted-syntax": [
        "error",
        {
          selector: `JSXAttribute[name.name=${TEXT_PROPS}] > Literal`,
          message: "Los textos visibles salen del catálogo ui/src/i18n/.",
        },
        {
          // `react/jsx-no-literals` no mira dentro de `a ? "x" : "y"` ni de `a && "x"`.
          selector: `:matches(JSXElement, JSXFragment) > JSXExpressionContainer :matches(ConditionalExpression, LogicalExpression) > ${STRING}`,
          message: "Los textos visibles salen del catálogo ui/src/i18n/.",
        },
      ],
    },
  },
  {
    files: ["ui/src/ipc/**"],
    rules: { "no-restricted-imports": "off" },
  },
  {
    files: SCRIPTS,
    languageOptions: { globals: globals.node },
    rules: {
      ...js.configs.recommended.rules,
      ...limits,
      "max-lines-per-function": [
        "error",
        { max: 60, skipBlankLines: true, skipComments: true },
      ],
    },
  },
  {
    files: SCRIPT_TESTS,
    rules: {
      "max-lines": [
        "error",
        { max: 400, skipBlankLines: true, skipComments: true },
      ],
    },
  },
);
