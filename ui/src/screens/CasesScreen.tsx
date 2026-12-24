import { ScreenTitle } from "../components/ScreenTitle";
import { Pager } from "../components/Pager";
import { useMessages } from "../i18n/I18nProvider";
import type { Mode, ScreenOf } from "../ipc/types";
import type { Send } from "../state/useController";
import { useCoreText } from "../components/coreText";

/**
 * Expedientes del almacén abierto y las formas de empezar un intercambio. El
 * modo solo elige rótulos; lo que se ofrece lo decide la proyección.
 */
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
  const side = mode === "source" ? "source" : "viewer";
  return (
    <>
      <div className="section-title">
        <ScreenTitle>{t.title}</ScreenTitle>
        <div className="actions">
          {screen.can_import && (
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
            {t.open[side]}
          </button>
          <button onClick={() => send({ type: "scan_start" })}>{t.scan}</button>
          <button onClick={onDuress}>{t.duress}</button>
        </div>
      </div>
      {screen.cases.length === 0 ? (
        <p>{t.empty}</p>
      ) : (
        <ul className="cases">
          {screen.cases.map(({ id, label, short_id }) => (
            <li key={id}>
              <button onClick={() => send({ type: "open_case", id })}>
                <strong>{label ?? core.receipt(short_id)}</strong>
                <small>{id}</small>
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
