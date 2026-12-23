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

const warn = (entry) =>
  Array.isArray(entry) ? ["warn", ...entry.slice(1)] : "warn";
const isOff = (entry) => {
  const level = Array.isArray(entry) ? entry[0] : entry;
  return level === "off" || level === 0;
};
/** Las mismas reglas, como aviso: para carpetas que otros están ordenando. */
const asWarnings = (rules) =>
  Object.fromEntries(
    Object.entries(rules).map(([name, entry]) => [
      name,
      isOff(entry) ? entry : warn(entry),
    ]),
  );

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
    files: ["ui/src/ipc/**"],
    rules: { "no-restricted-imports": "off" },
  },
  {
    files: SCRIPTS,
    languageOptions: { globals: globals.node },
    rules: asWarnings({ ...js.configs.recommended.rules, ...limits }),
  },
);
