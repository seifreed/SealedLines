import { Lines } from "../../components/Lines";
import { useMessages } from "../../i18n/I18nProvider";
import type { CaseView, Line } from "../../ipc/types";
import type { Send } from "../../state/useController";

/** El tramo tal como lo ve quien recibe: lo no autorizado queda como hueco. */
export function asRecipient(caseView: CaseView): Line[] {
  return caseView.lines.map((line) =>
    caseView.authorized.includes(line.position)
      ? line
      : { kind: "private", position: line.position },
  );
}

/** Lo que la fuente ya ha autorizado o reservado, y cómo compartir de nuevo. */
export function AuthorizedPanel({
  caseView,
  send,
}: {
  caseView: CaseView;
  send: Send;
}) {
  const t = useMessages().caseFile.authorized;
  return (
    <section className="preview-panel">
      <h2 className="title-sub">{t.title}</h2>
      <p>{t.count(caseView.authorized.length, caseView.lines.length)}</p>
      <Lines label={t.label} lines={asRecipient(caseView)} />
      <button onClick={() => send({ type: "share_again" })}>
        {t.shareAgain}
      </button>
      <p>{t.shareAgainNote}</p>
    </section>
  );
}
