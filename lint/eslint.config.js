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

/** Atributos cuyo valor lee una persona o un lector de pantalla. */
const TEXT_PROPS =
  "/^(aria-label|aria-description|placeholder|title|alt|label)$/";
/** Una cadena escrita en el código, con comillas o como plantilla. */
const STRING = ":matches(Literal[raw=/^[\"']/], TemplateLiteral)";

/**
 * La proyección decide (docs/decisions/0019-la-proyeccion-decide.md): la
 * interfaz no repite reglas del núcleo. Estas formas son las que tenían las
 * once reglas retiradas de `ui/src/lib/rules.ts`.
 */
const CORE_STATE = {
  // Los estados del núcleo solo se nombran como tipo en `ipc/types.ts`.
  selector:
    ":not(TSLiteralType) > Literal[value=/^(pendiente|cotejado|discrepancia|satisfecha|cancelada)$/]",
  message:
    "El estado lo decide el núcleo: usa can_exchange, cancellable, reactivable o el campo de la proyección que corresponda.",
};
const DECIDED = [
  CORE_STATE,
  {
    selector: `CallExpression[callee.property.name=/^(includes|startsWith|endsWith|indexOf|search|match)$/] > ${STRING}.arguments`,
    message:
      "No se decide por el texto de un mensaje del núcleo: usa el campo de la proyección.",
  },
  {
    selector:
      ":not(TSLiteralType) > Literal[value=/^[A-Z][A-Z0-9]*(_[A-Z0-9]+)+$/]",
    message:
      "La interfaz no conoce los códigos de fallo del núcleo: la ayuda llega en `help`.",
  },
  {
    selector: "MemberExpression[property.name='error_code']",
    message:
      "El código del fallo es para el diagnóstico: la interfaz usa `error` y `help`.",
  },
  {
    selector:
      "JSXAttribute[name.name=/^(minLength|maxLength)$/] > Literal, JSXAttribute[name.name=/^(minLength|maxLength)$/] > JSXExpressionContainer > Literal",
    message: "Los límites del núcleo llegan en `limits`.",
  },
  {
    selector:
      "BinaryExpression[operator=/^[<>]=?$/][left.property.name='length'] > Literal.right[value>1]",
    message:
      "El tamaño de página es del núcleo: usa `has_next` o el campo que corresponda.",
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
        // Esta regla sustituye a la del bloque anterior: se repite su lista.
        ...DECIDED,
      ],
    },
  },
  {
    // El catálogo da nombre a cada estado del núcleo: ahí sí se escriben.
    files: ["ui/src/i18n/es/**/*.ts"],
    rules: {
      "no-restricted-syntax": [
        "error",
        ...DECIDED.filter((rule) => rule !== CORE_STATE),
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
