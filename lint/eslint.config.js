// Reglas de calidad de la interfaz y de los guiones del repositorio.
//
// El analizador vive en `lint/` con su propio TypeScript 6: `typescript-eslint`
// todavía no admite el compilador de TypeScript 7 que usa el proyecto. El
// motivo y las pruebas están en docs/decisions/0016-lint-y-tipos-estrictos.md.
import { fileURLToPath } from "node:url";

import js from "@eslint/js";
import jsxA11y from "eslint-plugin-jsx-a11y";
import react from "eslint-plugin-react";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

import {
  AXE,
  LAYERS,
  TAURI,
  borders,
  noNetwork,
  restricted,
} from "./borders.js";
import {
  CATALOG_FIGURE,
  CATALOG_TEXT,
  CORE_STATE,
  DECIDED,
  FIXED_FIGURE,
  KEY_READERS,
  MESSAGE_KEY,
} from "./decided.js";

// `pathname` da «/D:/…» en Windows; fileURLToPath devuelve la ruta nativa.
const root = fileURLToPath(new URL("..", import.meta.url));
const UI = ["ui/src/**/*.{ts,tsx}", "vite.config.ts"];
const TESTS = ["ui/src/**/*.test.{ts,tsx}", "ui/src/test/**"];
const SCRIPTS = ["verify/**/*.mjs", "scripts/**/*.mjs", "lint/**/*.{js,mjs}"];
const SCRIPT_TESTS = [
  "verify/**/*.test.mjs",
  "verify/test/**",
  "scripts/**/*.test.mjs",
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

/**
 * Un catálogo solo aporta datos: textos con huecos `{nombre}` y formas
 * plurales. Rellenar, elegir la forma, enumerar y escribir cifras es de
 * `ui/src/i18n/format.ts`, igual para los siete idiomas.
 */
const CATALOG_DATA = [
  {
    selector: ":function",
    message:
      "Un catálogo no lleva funciones: escribe el texto con huecos y que lo componga `format`.",
  },
  {
    selector:
      ":matches(CallExpression, NewExpression, TaggedTemplateExpression)",
    message:
      "Un catálogo no ejecuta nada: plurales, listas y cifras los compone `format`.",
  },
  {
    selector: "TemplateLiteral[expressions.length>0]",
    message: "Un catálogo no interpola: el dato entra por un hueco `{nombre}`.",
  },
  {
    selector: "ImportDeclaration[importKind!='type']",
    message: "Un catálogo solo importa tipos: no depende de ningún código.",
  },
];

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
      eqeqeq: ["error", "always"],
      ...noNetwork,
      // La API de Tauri solo se toca desde `ui/src/ipc/`, y axe desde el arnés.
      ...restricted(TAURI, AXE),
    },
  },
  ...LAYERS.map((layer) => ({
    files: [`ui/src/${layer}/**/*.{ts,tsx}`],
    ignores: TESTS,
    rules: borders(layer),
  })),
  {
    // El arnés único: solo él ejecuta axe.
    files: ["ui/src/test/harness.tsx"],
    rules: restricted(TAURI),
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
    files: ["ui/src/**/*.{ts,tsx}"],
    ignores: TESTS,
    rules: { "no-restricted-syntax": ["error", ...DECIDED] },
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
      // Esta regla sustituye a la del bloque anterior: se repite su lista.
      "no-restricted-syntax": [
        "error",
        ...CATALOG_TEXT,
        ...DECIDED,
        FIXED_FIGURE,
      ],
    },
  },
  {
    // Los dos sitios que leen la clave de un mensaje del núcleo: quien lo
    // redacta y quien reconoce un rechazo del adaptador.
    files: KEY_READERS,
    rules: {
      "no-restricted-syntax": [
        "error",
        ...DECIDED.filter((rule) => rule !== MESSAGE_KEY),
      ],
    },
  },
  {
    // El catálogo da nombre a cada estado del núcleo: ahí sí se escriben.
    files: ["ui/src/i18n/*/**/*.ts"],
    rules: {
      "no-restricted-syntax": [
        "error",
        ...DECIDED.filter((rule) => rule !== CORE_STATE),
        ...CATALOG_FIGURE,
        ...CATALOG_DATA,
      ],
    },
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
    // La página de Verify se ejecuta en un navegador y tampoco usa red ni almacenamiento.
    files: ["verify/web/*.mjs"],
    languageOptions: { globals: globals.browser },
    rules: noNetwork,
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
