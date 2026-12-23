import { useMessages } from "../../i18n/I18nProvider";
import type { CaseView, PreviousOption } from "../../ipc/types";
import { pos } from "../../lib/format";
import type { Confirmation } from "../../state/useConfirm";

type Ask = (confirmation: Confirmation) => void;

/** Pedir el anterior a una línea visible, si el núcleo lo admite. */
function PreviousRequest({
  option,
  ask,
}: {
  option: PreviousOption;
  ask: Ask;
}) {
  const t = useMessages().caseFile.previous;
  const { position, status, request } = option;
  return (
    <div>
      <span>{t.context(pos(position))}</span>
      <button
        disabled={request === null}
        onClick={() =>
          request !== null &&
          ask({
            title: t.title(pos(position)),
            body: t.body,
            action: { type: "request", position: request },
            codes: { type: "request", position: request, codes: true },
          })
        }
      >
        {t.ask}
      </button>
      {status !== "eligible" && <small>{t[status]}</small>}
    </div>
  );
}

/** Lo que se puede pedir a la fuente: cada hueco y el anterior a cada visible. */
export function RequestOptions({
  caseView,
  ask,
}: {
  caseView: CaseView;
  ask: Ask;
}) {
  const t = useMessages().caseFile.request;
  const hidden = caseView.lines.filter((line) => line.kind === "private");
  return (
    <div className="requests">
      {hidden.map(({ position }) => (
        <div key={position}>
          <span>{t.message(pos(position))}</span>
          <button
            disabled={!caseView.requestable.includes(position)}
            onClick={() =>
              ask({
                title: t.title(pos(position)),
                body: t.body,
                action: { type: "request", position },
                codes: { type: "request", position, codes: true },
              })
            }
          >
            {t.ask}
          </button>
        </div>
      ))}
      {caseView.previous.map((option) => (
        <PreviousRequest key={option.position} option={option} ask={ask} />
      ))}
    </div>
  );
}

/** Peticiones ya creadas en este dispositivo y su estado. */
export function RequestList({
  caseView,
  ask,
}: {
  caseView: CaseView;
  ask: Ask;
}) {
  const t = useMessages().caseFile.requests;
  const { requests, cancellable, reactivable } = caseView;
  if (requests.length === 0) return null;
  /** Lo que el núcleo admite hacer con la petición de una posición. */
  const changes = (position: number): Confirmation[] => [
    ...(cancellable.includes(position)
      ? [
          {
            title: t.cancel,
            body: t.cancelBody,
            action: { type: "cancel_request", position } as const,
          },
        ]
      : []),
    ...(reactivable.includes(position)
      ? [
          {
            title: t.reactivate,
            body: t.reactivateBody,
            action: { type: "reactivate_request", position } as const,
          },
        ]
      : []),
  ];
  return (
    <section>
      <h2 className="title-sub">{t.title}</h2>
      {requests.map(([position, state]) => (
        <div className="operation" key={position}>
          <span>{t.row(pos(position), t.states[state])}</span>
          {changes(position).map((change) => (
            <button key={change.action.type} onClick={() => ask(change)}>
              {change.title}
            </button>
          ))}
        </div>
      ))}
    </section>
  );
}
