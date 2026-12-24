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
  const stop = subscribe("privacy-lock", vi.fn());
  await vi.waitFor(() =>
    expect(reports()).toEqual([["report_ui_error", { kind: "ipc_rejected" }]]),
  );
  expect(stop).not.toThrow();
  // Cancelar una suscripción fallida no anota otro fallo.
  await Promise.resolve();
  expect(reports()).toHaveLength(1);
});
