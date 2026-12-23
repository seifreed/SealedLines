import { Component, type ReactNode } from "react";
import { useMessages } from "../i18n/I18nProvider";
import { ScreenTitle } from "./ScreenTitle";

/** Aviso fijo: no depende del error, que puede contener texto privado. */
function CrashNotice() {
  const t = useMessages().crash;
  return (
    <main>
      <div role="alert">
        <ScreenTitle look="plain">{t.body}</ScreenTitle>
      </div>
      <button className="primary" onClick={() => window.location.reload()}>
        {t.reload}
      </button>
    </main>
  );
}

/**
 * Última barrera de la interfaz. Muestra un aviso fijo: el error no se guarda,
 * no se pinta ni se registra, porque puede contener texto de la conversación.
 */
export class ErrorBoundary extends Component<
  {
    /** Avisa del fallo, sin el error: quien lo recibe solo anota que ocurrió. */
    onError: () => void;
    children: ReactNode;
  },
  { failed: boolean }
> {
  override state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  override componentDidCatch() {
    this.props.onError();
  }
  override render() {
    return this.state.failed ? <CrashNotice /> : this.props.children;
  }
}
