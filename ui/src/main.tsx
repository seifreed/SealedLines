import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { I18nProvider } from "./i18n/I18nProvider";
import { detectLocale } from "./i18n/locales";
import { installGlobalReporting, reportUiError } from "./ipc/report";
import "./styles/index.css";
installGlobalReporting();
const root = document.getElementById("root");
if (!root) throw new Error("Falta el elemento raíz de la interfaz");
createRoot(root, {
  // React escribiría el error completo en la consola: aquí solo se anota el tipo.
  onCaughtError: () => undefined,
  onUncaughtError: () => {
    reportUiError("unhandled_error");
  },
  onRecoverableError: () => undefined,
}).render(
  <I18nProvider locale={detectLocale(navigator.languages)}>
    <ErrorBoundary onError={() => reportUiError("render")}>
      <App />
    </ErrorBoundary>
  </I18nProvider>,
);
