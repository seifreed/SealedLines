// Toda cifra que cuenta algo se escribe con los millares del idioma, esté en
// la pantalla que esté. El núcleo acota hoy casi todas por debajo de mil; la
// interfaz no conoce esos límites, y aquí se le dan cifras mayores.
import { render, screen } from "@testing-library/react";
import { AppHeader } from "../components/AppHeader";
import { caseOf, hidden, viewOf } from "../test/harness";
import { AuthorizedPanel } from "../screens/case/AuthorizedPanel";
import { DraftScreen } from "../screens/DraftScreen";

/** Las posiciones 1…`length`. */
const positions = (length: number) =>
  Array.from({ length }, (_, index) => index + 1);
const lines = positions(1_200).map(hidden);

it("cantidades: lo elegido de un borrador", () => {
  render(
    <DraftScreen
      screen={{ type: "draft", lines }}
      limits={viewOf().limits}
      recipient={{ value: { label: "" }, set: vi.fn() }}
      selection={{ value: { slots: positions(1_000) }, set: vi.fn() }}
      send={vi.fn()}
    />,
  );
  screen.getByText("Vas a compartir 1 000 de 1 200 mensajes.");
});

it("cantidades: lo autorizado de un expediente", () => {
  render(
    <AuthorizedPanel
      caseView={caseOf({ lines, authorized: positions(1_000) })}
      send={vi.fn()}
    />,
  );
  screen.getByText(
    "1 000 de 1 200 posiciones. La escritura local no confirma recepción.",
  );
});

it("cantidades: el porcentaje de ampliación", () => {
  render(
    <AppHeader
      mode={null}
      locked
      largeText={false}
      zoomPercent={1_250}
      onZoom={vi.fn()}
      onHome={vi.fn()}
      onLock={vi.fn()}
      onPanic={vi.fn()}
    />,
  );
  screen.getByRole("button", { name: "Ampliar al 1 250 %" });
});
