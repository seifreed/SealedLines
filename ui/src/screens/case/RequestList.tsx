import { useId } from "react";
import { useFormat, useMessages } from "../../i18n/I18nProvider";
import type { CaseView, PreviousOption, RequestView } from "../../ipc/types";
import { pos } from "../../lib/format";
import type { Confirmation } from "../../state/useConfirm";

type Ask = (confirmation: Confirmation) => void;

// En las tres listas cada fila repite los mismos botones: la descripción de
// cada uno es el texto de su fila, que dice de qué mensaje se trata.

/** Pedir el anterior a una línea visible, si el núcleo lo admite. */
function PreviousRequest({
  option,
  ask,
}: {
  option: PreviousOption;
  ask: Ask;
}) {
  const { caseFile, files } = useMessages();
  const t = caseFile.previous;
  const format = useFormat();
  const { position, status, request } = option;
  const row = useId();
  return (
    <div>
      <span id={row}>
        {format.text(t.context, { position: pos(position) })}
      </span>
      <button
        aria-describedby={row}
        disabled={request === null}
        onClick={() =>
          request !== null &&
          ask({
            title: format.text(t.title, { position: pos(position) }),
            body: t.body,
            action: { type: "request", position: request, file: files.request },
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

/**
 * Lo que se puede pedir a la fuente: cada hueco y el anterior a cada visible.
 * Sin nada que pedir, como en el expediente de la fuente, no pinta nada.
 */
export function RequestOptions({
  caseView,
  ask,
}: {
  caseView: CaseView;
  ask: Ask;
}) {
  const { caseFile, files } = useMessages();
  const t = caseFile.request;
  const format = useFormat();
  const hidden = caseView.lines.filter((line) => line.kind === "private");
  const id = useId();
  if (hidden.length === 0 && caseView.previous.length === 0) return null;
  return (
    <div className="requests">
      {hidden.map(({ position }) => (
        <div key={position}>
          <span id={`${id}-${position}`}>
            {format.text(t.message, { position: pos(position) })}
          </span>
          <button
            aria-describedby={`${id}-${position}`}
            disabled={!caseView.requestable.includes(position)}
            onClick={() =>
              ask({
                title: format.text(t.title, { position: pos(position) }),
                body: t.body,
                action: { type: "request", position, file: files.request },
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
  const format = useFormat();
  const { requests } = caseView;
  const id = useId();
  if (requests.length === 0) return null;
  /** Lo que el núcleo admite hacer con una petición. */
  const changes = ({
    position,
    cancellable,
    reactivable,
  }: RequestView): Confirmation[] => [
    ...(cancellable
      ? [
          {
            title: t.cancel,
            body: t.cancelBody,
            action: { type: "cancel_request", position } as const,
          },
        ]
      : []),
    ...(reactivable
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
      {requests.map((request) => (
        <div className="operation" key={request.position}>
          <span id={`${id}-${request.position}`}>
            {format.text(t.row, {
              position: pos(request.position),
              state: t.states[request.state],
            })}
          </span>
          {changes(request).map((change) => (
            <button
              key={change.action.type}
              aria-describedby={`${id}-${request.position}`}
              onClick={() => ask(change)}
            >
              {change.title}
            </button>
          ))}
        </div>
      ))}
    </section>
  );
}
