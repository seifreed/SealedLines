import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
export default defineConfig({
  root: "ui",
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2023" },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: "./src/test/setup.ts",
    // Holgado para los runners lentos; `asyncUtilTimeout` va en consonancia.
    testTimeout: 20_000,
    hookTimeout: 20_000,
    // La cobertura y sus umbrales los exige `npm test`, que es lo que ejecuta
    // el control. Una ejecución suelta de un archivo no la mide: con un solo
    // archivo los umbrales fallarían siempre.
    coverage: {
      enabled: false,
      provider: "v8",
      include: ["src/**/*.{ts,tsx}"],
      exclude: ["src/**/*.test.{ts,tsx}", "src/test/**"],
      reporter: ["text-summary"],
      thresholds: { lines: 90, branches: 85 },
    },
  },
});
