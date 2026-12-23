// Fronteras de la interfaz: qué no puede usar y qué puede importar cada carpeta.
// Las aplica `eslint.config.js`.

/**
 * Regla de producto: sin red ni almacenamiento web. La CSP ya lo impide al
 * ejecutar; esto lo impide al escribir.
 */
const NETWORK_AND_STORAGE = [
  "localStorage",
  "sessionStorage",
  "indexedDB",
  "caches",
  "fetch",
  "WebSocket",
  "XMLHttpRequest",
  "EventSource",
];
const NO_NETWORK =
  "La interfaz no usa la red ni el almacenamiento web: todo pasa por el núcleo.";
const HOSTS = ["window", "globalThis", "self"];

/**
 * Capas de la interfaz y qué puede importar cada una:
 * `ipc` ← `state` ← `App`; `i18n`, `lib` y `components` ← `screens` ← `App`.
 * De `ipc` y `state`, las pantallas y los componentes solo toman tipos: los
 * datos y las funciones les llegan por props.
 */
export const LAYERS = ["ipc", "state", "i18n", "lib", "components", "screens"];
const ALLOWED = {
  ipc: [],
  lib: [],
  i18n: [],
  state: ["ipc", "i18n", "lib"],
  components: ["i18n", "lib"],
  screens: ["i18n", "lib", "components"],
};
const TYPES_ONLY = {
  components: ["ipc", "state"],
  screens: ["ipc", "state"],
};
export const TAURI = {
  group: ["@tauri-apps/*"],
  message: "Usa la capa ui/src/ipc/ en lugar de la API de Tauri.",
};
export const AXE = {
  group: ["axe-core"],
  message:
    "La accesibilidad se comprueba con `expectAccessible` de ui/src/test/harness.tsx.",
};

/** Importar algo de la carpeta `layer`, desde cualquier profundidad. */
const from = (layer) => `^(\\.\\.?/)+(.*/)?${layer}(/|$)`;

/** `no-restricted-imports` con las fronteras de la carpeta `layer`. */
export function borders(layer) {
  const typesOnly = TYPES_ONLY[layer] ?? [];
  const closed = LAYERS.filter(
    (other) =>
      other !== layer &&
      !ALLOWED[layer].includes(other) &&
      !typesOnly.includes(other),
  );
  return restricted(
    ...(layer === "ipc" ? [] : [TAURI]),
    AXE,
    ...closed.map((other) => ({
      regex: from(other),
      message: `ui/src/${layer}/ no importa de ui/src/${other}/.`,
    })),
    ...typesOnly.map((other) => ({
      regex: from(other),
      allowTypeImports: true,
      message: `ui/src/${layer}/ solo importa tipos de ui/src/${other}/: lo demás le llega por props.`,
    })),
  );
}

/** `no-restricted-imports` que distingue las importaciones de solo tipos. */
export function restricted(...patterns) {
  return {
    "no-restricted-imports": "off",
    "@typescript-eslint/no-restricted-imports": ["error", { patterns }],
  };
}

/** Reglas que impiden usar la red y el almacenamiento web. */
export const noNetwork = {
  "no-restricted-globals": [
    "error",
    ...NETWORK_AND_STORAGE.map((name) => ({ name, message: NO_NETWORK })),
  ],
  "no-restricted-properties": [
    "error",
    ...HOSTS.flatMap((object) =>
      NETWORK_AND_STORAGE.map((property) => ({
        object,
        property,
        message: NO_NETWORK,
      })),
    ),
    { object: "navigator", property: "sendBeacon", message: NO_NETWORK },
  ],
};
