import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { I18nProvider } from "./i18n/I18nProvider";
import { detectLocale } from "./i18n/locales";
import { installGlobalReporting, reportUiError } from "./ipc/report";
import "./styles/index.css";
installGlobalReporting();
// React escribiría el error completo en la consola: aquí solo se anota el tipo.
const root = document.getElementById("root");
if (!root) throw new Error("Falta el elemento raíz de la interfaz");
// Se exporta para que quien la monta pueda desmontarla; las pruebas lo hacen al terminar.
export const mounted = createRoot(root, {
  onCaughtError: () => undefined,
  onUncaughtError: () => {
    reportUiError("unhandled_error");
  },
  onRecoverableError: () => undefined,
});
mounted.render(
  <I18nProvider locale={detectLocale(navigator.languages)}>
    <ErrorBoundary onError={() => reportUiError("render")}>
      <App />
    </ErrorBoundary>
  </I18nProvider>,
);
