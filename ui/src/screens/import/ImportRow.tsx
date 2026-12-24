import { useId } from "react";
import { useFormat, useMessages } from "../../i18n/I18nProvider";
import type { Messages } from "../../i18n/catalog";
import type { Format } from "../../i18n/format";
import type { ReviewRow } from "../../ipc/types";
import type { Send } from "../../state/useController";
import { useCoreText } from "../../components/coreText";

/** Número del registro y, si el origen las tiene, las líneas que ocupa. */
function numbered(
  format: Format,
  t: Messages["review"]["record"],
  { record, lines }: ReviewRow,
): string {
  if (lines === null) return format.text(t.plain, { record });
  const [first, last] = lines;
  if (first === last) return format.text(t.line, { record, first });
  return format.text(t.lines, { record, first, last });
}

/** Título de un registro: su número, sus líneas y si es una barrera. */
function RecordTitle({ row }: { row: ReviewRow }) {
  const t = useMessages().review;
  const format = useFormat();
  const title = numbered(format, t.record, row);
  return row.barrier ? format.text(t.barrier, { title }) : title;
}

/** Un registro del archivo: su texto, sus avisos y cómo marcarlo como barrera. */
export function ImportRow({ row, send }: { row: ReviewRow; send: Send }) {
  const t = useMessages().review;
  const format = useFormat();
  const core = useCoreText();
  // Cada fila repite el mismo botón: su descripción dice de qué registro es.
  const title = useId();
  return (
    <li>
      <strong id={title}>
        <RecordTitle row={row} />
      </strong>
      <small>
        {row.header} {row.label}
      </small>
      <p className="body" dir="auto">
        {row.text}
      </p>
      {row.truncated && <p className="warning">{t.truncated}</p>}
      {row.marked && (
        <details>
          <summary>{t.invisible}</summary>
          <p className="body">
            {row.marked
              .map((segment) =>
                "code" in segment
                  ? format.text(t.invisibleCode, { code: segment.code })
                  : segment.text,
              )
              .join("")}
          </p>
        </details>
      )}
      {row.warnings.map((warning) => (
        <p className="warning" key={warning}>
          {core.warning(warning)}
        </p>
      ))}
      {!row.barrier && (
        <button
          aria-describedby={title}
          onClick={() => send({ type: "mark_barrier", record: row.record })}
        >
          {t.markBarrier}
        </button>
      )}
    </li>
  );
}
