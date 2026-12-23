import { useMessages } from "../../i18n/I18nProvider";
import type { ImportProfile, ReviewRow } from "../../ipc/types";
import { revealInvisible } from "../../lib/format";
import { citesFileLines, warnsOfInvisible } from "../../lib/rules";
import type { Send } from "../../state/useController";

/** Un registro del archivo: su texto, sus avisos y cómo marcarlo como barrera. */
export function ImportRow({
  row,
  profile,
  send,
}: {
  row: ReviewRow;
  profile: ImportProfile;
  send: Send;
}) {
  const t = useMessages().review;
  const fileLines = citesFileLines(profile)
    ? ([row.first_line, row.last_line] as const)
    : null;
  return (
    <li>
      <strong>{t.record(row.record, fileLines, row.barrier)}</strong>
      <small>
        {row.header} {row.label}
      </small>
      <p className="body" dir="auto">
        {row.text}
      </p>
      {row.truncated && <p className="warning">{t.truncated}</p>}
      {warnsOfInvisible(row.warnings) && (
        <details>
          <summary>{t.invisible}</summary>
          <p className="body">{revealInvisible(row.text)}</p>
        </details>
      )}
      {row.warnings.map((warning) => (
        <p className="warning" key={warning}>
          {warning}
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
