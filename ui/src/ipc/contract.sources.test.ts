// Conjuntos cerrados del contrato que la prueba dorada todavía no enumera: se
// comparan con la fuente Rust que los define, leída como texto. Cuando la
// dorada los incluya, pasan a `contract.test.ts` con los demás.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { literals } from "../test/golden";
import type { CoreEvent } from "./events";
import type { UiErrorKind } from "./report";
import type { Action, DemoStage, Mode } from "./types";

const rust = (path: string) =>
  readFileSync(join(import.meta.dirname, "../../..", path), "utf8");
const ACTION = rust("crates/desktop/src/action.rs");
const ADAPTER = rust("src-tauri/src/ipc.rs");
const DEMO = rust("crates/app/src/demo.rs");

/** Variantes de un `enum` sin campos, en el orden de la fuente. */
function variants(source: string, name: string): string[] {
  const body = new RegExp(`enum ${name} \\{([^}]*)\\}`).exec(source)?.[1];
  if (body === undefined) throw new Error(`No se encuentra enum ${name}`);
  return Array.from(body.matchAll(/^\s*(\w+),/gm), (match) => match[1] ?? "");
}
/** La regla `rename_all` de serde escrita justo encima del `enum`. */
function renaming(source: string, name: string): string {
  const rule = new RegExp(
    `rename_all = "(\\w+)"\\)\\]\\s*pub(?:\\(crate\\))? enum ${name} `,
  ).exec(source)?.[1];
  if (rule === undefined) throw new Error(`${name} no declara rename_all`);
  return rule;
}
const RENAME: Record<string, (variant: string) => string> = {
  lowercase: (variant) => variant.toLowerCase(),
  snake_case: (variant) =>
    variant.replace(/(?!^)[A-Z]/g, (letter) => `_${letter}`).toLowerCase(),
};
/** Los valores JSON de un `enum` de Rust, como los escribe serde. */
function serialized(source: string, name: string): string[] {
  const rename = RENAME[renaming(source, name)];
  if (!rename) throw new Error(`Regla de serde no prevista en ${name}`);
  return variants(source, name).map(rename);
}

/** Todos los valores de una unión, sin que falte ni sobre ninguno. */
const closed = <T extends string | number>() => {
  return <const V extends readonly T[]>(
    values: V & ([Exclude<T, V[number]>] extends [never] ? V : never),
  ): readonly T[] => values;
};
type Scope = Extract<Action, { type: "panic" }>["scope"];

it("contrato: los modos son los de `DesktopMode`", () => {
  const modes = closed<Mode>()(["source", "viewer"]);
  expect(serialized(ACTION, "DesktopMode")).toEqual(modes);
  // La dorada usa los dos, aunque no los enumera.
  for (const mode of modes)
    expect(literals).toContain(`{"type":"select_mode","mode":"${mode}"}`);
});

it("contrato: el alcance del pánico es el de `WipeScope`", () => {
  const scopes = closed<Scope>()(["current", "all"]);
  expect(serialized(ACTION, "WipeScope")).toEqual(scopes);
  expect(literals).toContain(
    `{"type":"panic","scope":"current","confirmed":true}`,
  );
  expect(literals).toContain(
    `{"type":"panic","scope":"all","confirmed":false}`,
  );
});

it("contrato: los fallos que la interfaz notifica son los de `UiErrorKind`", () => {
  const kinds = closed<UiErrorKind>()([
    "render",
    "unhandled_error",
    "unhandled_rejection",
    "ipc_rejected",
  ]);
  expect(serialized(ADAPTER, "UiErrorKind")).toEqual(kinds);
});

it("contrato: los avisos que la interfaz escucha son los que emite el adaptador", () => {
  const events = closed<CoreEvent>()([
    "privacy-lock",
    "privacy-cover",
    "privacy-focus",
    "vault-status",
  ]);
  const module = /mod ui_event \{([^}]*)\}/.exec(ADAPTER)?.[1] ?? "";
  const emitted = Array.from(
    module.matchAll(/const \w+: &str = "([^"]+)";/g),
    (match) => match[1],
  );
  expect(emitted).toEqual(events);
});

it("contrato: las etapas del ejemplo son los números de `Stage::number`", () => {
  const stages = closed<DemoStage>()([0, 1, 2]);
  const numbers = /fn number\(self\) -> u8 \{([^}]*)\}/.exec(DEMO)?.[1] ?? "";
  const numbered = Array.from(
    numbers.matchAll(/Self::(\w+) => (\d+),/g),
    (match) => [match[1], Number(match[2])],
  );
  expect(numbered.map(([name]) => name)).toEqual(variants(DEMO, "Stage"));
  expect(numbered.map(([, number]) => number)).toEqual(stages);
  // La dorada solo fija la última etapa.
  expect([...literals].some((text) => text.includes(`"stage":2`))).toBe(true);
});
