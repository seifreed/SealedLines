import { Component, type ReactNode } from "react";
import { useMessages } from "../i18n/I18nProvider";
import { reportUiError } from "../ipc/report";

/** Aviso fijo: no depende del error, que puede contener texto privado. */
function CrashNotice() {
  const t = useMessages().crash;
  return (
    <main>
      <p role="alert" className="error">
        {t.body}
      </p>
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
  { children: ReactNode },
  { failed: boolean }
> {
  override state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  override componentDidCatch() {
    reportUiError("render");
  }
  override render() {
    return this.state.failed ? <CrashNotice /> : this.props.children;
  }
}
