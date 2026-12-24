import { AppDialogs } from "./components/AppDialogs";
import { AppFooter } from "./components/AppFooter";
import { AppHeader } from "./components/AppHeader";
import { CoveredView } from "./components/CoveredView";
import { Notices } from "./components/Notices";
import { CurrentScreen } from "./screens/CurrentScreen";
import { useController } from "./state/useController";
import { useDialogs } from "./state/useDialogs";
import { useForms } from "./state/useForms";
import { usePrivacy } from "./state/usePrivacy";
import { useScreenFocus } from "./state/useScreenFocus";
import { useZoom } from "./state/useZoom";

/**
 * Carcasa de la aplicación: cabecera, la pantalla que pide el núcleo, pie y
 * diálogos. Todo el contenido se retira del DOM mientras la vista está cubierta.
 */
export function App() {
  const controller = useController();
  const { view, busy, act, refresh, send, showError, showLocked } = controller;
  const zoom = useZoom(showError);
  const dialogs = useDialogs(view.screen.type);
  const forms = useForms(view);
  const { covered, uncover } = usePrivacy({
    act,
    refresh,
    onLock: showLocked,
    onHide: dialogs.close,
  });
  const main = useScreenFocus({
    screen: view.screen.type,
    busy,
    covered,
    dialog: dialogs.open,
  });
  return (
    <>
      <AppHeader
        mode={view.mode}
        locked={view.locked}
        largeText={zoom.largeText}
        zoomPercent={zoom.nextPercent}
        onZoom={zoom.toggle}
        onHome={() => send({ type: "home" })}
        onLock={() => send({ type: "lock" })}
        onPanic={() => dialogs.openPanel("panic")}
      />
      {covered ? (
        <CoveredView onUncover={uncover} />
      ) : (
        <main ref={main} aria-busy={busy}>
          <Notices view={view} notes={controller.notes} />
          <fieldset className="workspace" disabled={busy}>
            <CurrentScreen {...{ controller, dialogs, forms }} />
          </fieldset>
        </main>
      )}
      <AppFooter />
      {!covered && <AppDialogs dialogs={dialogs} view={view} send={send} />}
    </>
  );
}
