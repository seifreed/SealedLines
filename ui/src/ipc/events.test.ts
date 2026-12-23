import { core } from "../test/harness";
import { subscribe } from "./events";

const reports = () => core.calls.filter(([command]) => command !== "dispatch");

it("avisos: suscribirse escucha el aviso y cancelar deja de escucharlo", async () => {
  const handler = vi.fn();
  const stop = subscribe("privacy-cover", handler);
  core.listeners.get("privacy-cover")?.();
  expect(handler).toHaveBeenCalledOnce();
  stop();
  await vi.waitFor(() =>
    expect(core.listeners.has("privacy-cover")).toBe(false),
  );
  expect(reports()).toEqual([]);
});

it("avisos: un fallo al suscribirse se anota solo con su tipo y cancelar no lanza", async () => {
  core.fail = "reject";
  const handler = vi.fn();
  const stop = subscribe("privacy-lock", handler);
  await vi.waitFor(() =>
    expect(reports()).toEqual([["report_ui_error", { kind: "ipc_rejected" }]]),
  );
  expect(core.listeners.has("privacy-lock")).toBe(false);
  expect(stop).not.toThrow();
  // La cancelación de una suscripción fallida tampoco deja un rechazo suelto.
  await Promise.resolve();
  expect(handler).not.toHaveBeenCalled();
  expect(reports()).toHaveLength(1);
});
