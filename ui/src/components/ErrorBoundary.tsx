import { Component, type ReactNode } from "react";
import { reportUiError } from "../ipc/report";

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
    if (!this.state.failed) return this.props.children;
    return (
      <main>
        <p role="alert" className="error">
          La pantalla ha dejado de funcionar. Tus datos siguen protegidos en el
          almacén. Recarga para continuar.
        </p>
        <button className="primary" onClick={() => window.location.reload()}>
          Recargar
        </button>
      </main>
    );
  }
}
