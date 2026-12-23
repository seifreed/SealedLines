// Los textos que escribe el núcleo llegan en castellano. Aquí se reconocen por
// su entrada en `es` y se devuelve la del idioma activo: el núcleo no cambia y
// la interfaz no decide nada con ellos. Uno que no se reconozca se enseña como
// llega. Motivo: docs/decisions/0024-interfaz-en-siete-idiomas.md.
import { es } from "./es";
import type { Catalog as Messages } from "./messages";

/** Grupos de textos del núcleo en el catálogo. */
export type CoreGroup = keyof Messages["core"];

/**
 * Traduce un texto del núcleo al idioma activo. Con `only`, solo si es de ese
 * grupo: así un dato de la persona no se confunde con un texto de otro grupo.
 */
export type CoreText = (text: string, only?: CoreGroup) => string;

type Texts = Readonly<Record<string, string>>;

/**
 * Entradas que pueden llegar como texto ya redactado: las del núcleo y los
 * fallos que la interfaz guarda escritos mientras duran.
 */
function groupsOf(messages: Messages): Readonly<Record<string, Texts>> {
  return { ...messages.core, own: messages.errors };
}

interface Entry {
  group: string;
  key: string;
}
interface Template extends Entry {
  pattern: RegExp;
}

const HOLE = /\{(\w+)\}/g;
const HAS_HOLE = /\{\w+\}/;

/** Expresión que casa con una entrada con huecos y captura cada dato. */
function patternOf(text: string): RegExp {
  const literal = text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(
    `^${literal.replace(/\\\{(\w+)\\\}/g, "(?<$1>.+?)")}$`,
    "u",
  );
}

const exact = new Map<string, Entry>();
const templates: Template[] = [];
for (const [group, texts] of Object.entries(groupsOf(es)))
  for (const [key, text] of Object.entries(texts)) {
    if (HAS_HOLE.test(text))
      templates.push({ group, key, pattern: patternOf(text) });
    else exact.set(text, { group, key });
  }

/** Entrada de `es` que corresponde a un texto del núcleo, con sus datos. */
function entryOf(
  text: string,
  only?: CoreGroup,
): { entry: Entry; values: Readonly<Record<string, string>> } | undefined {
  const within = ({ group }: Entry) => only === undefined || group === only;
  const entry = exact.get(text);
  if (entry && within(entry)) return { entry, values: {} };
  for (const template of templates.filter(within)) {
    const match = template.pattern.exec(text);
    if (match) return { entry: template, values: match.groups ?? {} };
  }
  return undefined;
}

/** Clave del catálogo, «grupo.clave», de un texto del núcleo; nada si no la tiene. */
export function coreKey(text: string): string | undefined {
  const found = entryOf(text);
  return found && `${found.entry.group}.${found.entry.key}`;
}

/** Rellena los huecos de una entrada con los datos capturados. */
function fill(text: string, values: Readonly<Record<string, string>>): string {
  return text.replace(HOLE, (hole, name: string) => values[name] ?? hole);
}

/** Traductor de textos del núcleo al idioma de `messages`. */
export function coreTextFor(messages: Messages): CoreText {
  const groups = groupsOf(messages);
  return (text, only) => {
    const found = entryOf(text, only);
    if (!found) return text;
    const { group, key } = found.entry;
    return fill(groups[group]?.[key] ?? text, found.values);
  };
}
