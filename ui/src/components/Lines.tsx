import type { Line } from "../ipc/types";
import { pos } from "../lib/format";

type Revealed = Extract<Line, { kind: "revealed" }>;

interface Marks {
  /** Posiciones que esta salida añade. */
  newPositions: number[];
  /** Posiciones ya autorizadas antes. */
  authorizedPositions: number[];
  /** Vista de la fuente: distingue lo autorizado de lo que solo ve ella. */
  source: boolean;
}

function Mark({ position, marks }: { position: number; marks: Marks }) {
  if (marks.newPositions.includes(position)) return <strong>Nuevo</strong>;
  if (!marks.source) return null;
  return (
    <small>
      {marks.authorizedPositions.includes(position)
        ? "Ya autorizado"
        : "Solo tú"}
    </small>
  );
}

function RevealedLine({ line, marks }: { line: Revealed; marks: Marks }) {
  return (
    <div>
      <span className="alias">Alias {line.alias}</span>
      <Mark position={line.position} marks={marks} />
      <p className="body" dir="auto">
        {line.text}
      </p>
    </div>
  );
}

/** Tramo posición a posición. Un hueco solo muestra su posición. */
export function Lines({
  lines,
  label = "Mensajes",
  newPositions = [],
  authorizedPositions = [],
  source = false,
}: { lines: Line[]; label?: string } & Partial<Marks>) {
  const marks = { newPositions, authorizedPositions, source };
  return (
    <ol className="messages" aria-label={label}>
      {lines.map((line) => (
        <li key={line.position} className={line.kind}>
          <span className="position" aria-label={`Posición ${line.position}`}>
            {pos(line.position)}
          </span>
          {line.kind === "private" ? (
            <p>Mensaje privado</p>
          ) : (
            <RevealedLine line={line} marks={marks} />
          )}
        </li>
      ))}
    </ol>
  );
}
