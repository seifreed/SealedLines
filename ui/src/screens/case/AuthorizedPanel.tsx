import { Lines } from "../../components/Lines";
import { useMessages } from "../../i18n/I18nProvider";
import type { CaseView } from "../../ipc/types";
import type { Send } from "../../state/useController";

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
      <Lines label={t.label} lines={caseView.recipient} />
      <button onClick={() => send({ type: "share_again" })}>
        {t.shareAgain}
      </button>
      <p>{t.shareAgainNote}</p>
    </section>
  );
}
