import { ScreenTitle } from "../components/ScreenTitle";
import { Pager } from "../components/Pager";
import { useMessages } from "../i18n/I18nProvider";
import type { Mode, ScreenOf } from "../ipc/types";
import type { Send } from "../state/useController";
import { useCoreText } from "../components/coreText";

/** Expedientes del almacén abierto y las formas de empezar un intercambio. */
export function CasesScreen({
  screen,
  mode,
  send,
  onDuress,
}: {
  screen: ScreenOf<"cases">;
  mode: Mode | null;
  send: Send;
  onDuress: () => void;
}) {
  const { cases: t, dialogs } = useMessages();
  const core = useCoreText();
  const source = mode === "source";
  return (
    <>
      <div className="section-title">
        <ScreenTitle>{t.title}</ScreenTitle>
        <div className="actions">
          {source && (
            <button
              className="primary"
              onClick={() =>
                send({ type: "import", filter: dialogs.transcript })
              }
            >
              {t.import}
            </button>
          )}
          <button
            onClick={() =>
              send({ type: "choose_exchange", filter: dialogs.exchange })
            }
          >
            {source ? t.open.source : t.open.viewer}
          </button>
          <button onClick={() => send({ type: "scan_start" })}>{t.scan}</button>
          <button onClick={onDuress}>{t.duress}</button>
        </div>
      </div>
      {screen.cases.length === 0 ? (
        <p>{t.empty}</p>
      ) : (
        <ul className="cases">
          {screen.cases.map((c) => (
            <li key={c.id}>
              <button onClick={() => send({ type: "open_case", id: c.id })}>
                <strong>{c.label ?? core.receipt(c.short_id)}</strong>
                <small>{c.id}</small>
              </button>
            </li>
          ))}
        </ul>
      )}
      <Pager
        page={screen.page}
        hasNext={screen.has_next}
        previous={t.previous}
        next={t.next}
        showNumber
        onPage={(page) => send({ type: "list", page })}
      />
    </>
  );
}
