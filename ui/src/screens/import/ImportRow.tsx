import { useCoreText, useMessages } from "../../i18n/I18nProvider";
import type { ReviewRow } from "../../ipc/types";
import type { Send } from "../../state/useController";

/** Un registro del archivo: su texto, sus avisos y cómo marcarlo como barrera. */
export function ImportRow({ row, send }: { row: ReviewRow; send: Send }) {
  const t = useMessages().review;
  const core = useCoreText();
  return (
    <li>
      <strong>{t.record(row.record, row.lines, row.barrier)}</strong>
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
                  ? t.invisibleCode(segment.code)
                  : segment.text,
              )
              .join("")}
          </p>
        </details>
      )}
      {row.warnings.map((warning) => (
        <p className="warning" key={warning}>
          {core(warning)}
        </p>
      ))}
      {!row.barrier && (
        <button
          onClick={() => send({ type: "mark_barrier", record: row.record })}
        >
          {t.markBarrier}
        </button>
      )}
    </li>
  );
}
