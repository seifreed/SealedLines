import { useFormat, useMessages } from "../i18n/I18nProvider";
import type { Line } from "../ipc/types";
import { pos } from "../lib/format";
import { Segments, useShownText } from "./Segments";

type Revealed = Extract<Line, { kind: "revealed" }>;

interface Marks {
  /** Posiciones que esta salida añade. */
  newPositions: readonly number[];
  /** Posiciones ya autorizadas antes. */
  authorizedPositions: readonly number[];
  /** Vista de la fuente: distingue lo autorizado de lo que solo ve ella. */
  source: boolean;
}

function Mark({ position, marks }: { position: number; marks: Marks }) {
  const t = useMessages().lines;
  if (marks.newPositions.includes(position)) return <strong>{t.added}</strong>;
  if (!marks.source) return null;
  return (
    <small>
      {marks.authorizedPositions.includes(position)
        ? t.authorized
        : t.sourceOnly}
    </small>
  );
}

function RevealedLine({ line, marks }: { line: Revealed; marks: Marks }) {
  const t = useMessages().lines;
  const format = useFormat();
  const shown = useShownText();
  return (
    <div>
      <span className="alias">
        {format.text(t.alias, { alias: shown(line.alias) })}
      </span>
      <Mark position={line.position} marks={marks} />
      <p className="body" dir="auto">
        <Segments segments={line.text} />
      </p>
    </div>
  );
}

/** Tramo posición a posición. Un hueco solo muestra su posición. */
export function Lines({
  lines,
  label,
  newPositions = [],
  authorizedPositions = [],
  source = false,
}: { lines: readonly Line[]; label?: string } & Partial<Marks>) {
  const t = useMessages().lines;
  const format = useFormat();
  const marks = { newPositions, authorizedPositions, source };
  return (
    <ol className="messages" aria-label={label ?? t.label}>
      {lines.map((line) => (
        <li key={line.position} className={line.kind}>
          <span className="position">
            {/* Un `span` no admite nombre accesible: el lector de pantalla
                lee el texto oculto y no las dos cifras sueltas. */}
            <span aria-hidden="true">{pos(line.position)}</span>
            <span className="visually-hidden">
              {format.text(t.position, { position: String(line.position) })}
            </span>
          </span>
          {line.kind === "private" ? (
            <p>{t.private}</p>
          ) : (
            <RevealedLine line={line} marks={marks} />
          )}
        </li>
      ))}
    </ol>
  );
}
