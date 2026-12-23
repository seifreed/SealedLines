import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ErrorBoundary } from "./ErrorBoundary";
import { installGlobalReporting, reportUiError } from "./ipc/report";
import "./style.css";
installGlobalReporting();
// React escribiría el error completo en la consola: aquí solo se anota el tipo.
createRoot(document.getElementById("root")!, {
  onCaughtError: () => {},
  onUncaughtError: () => reportUiError("unhandled_error"),
  onRecoverableError: () => {},
}).render(
  <ErrorBoundary>
    <App />
  </ErrorBoundary>,
);
