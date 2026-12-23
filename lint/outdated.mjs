// Control de versiones del analizador. `npm outdated` no sirve tal cual: el
// analizador se queda a propósito en ESLint 9 y TypeScript 6 (decisión 0016).
// Aquí se exige lo demás al día y esas dos líneas en su última revisión.
import { execSync } from "node:child_process";
import { fileURLToPath } from "node:url";

/** Paquetes retenidos en una versión mayor anterior, con su motivo. */
const HELD = {
  eslint: "eslint-plugin-jsx-a11y 6.10.2 no admite ESLint 10",
  "@eslint/js": "acompaña a la versión de ESLint",
  typescript: "typescript-eslint 8.77.0 exige TypeScript <6.1.0",
};

function outdated() {
  const cwd = fileURLToPath(new URL(".", import.meta.url));
  try {
    return execSync("npm outdated --json", { cwd, encoding: "utf8" });
  } catch (error) {
    // `npm outdated` termina con 1 cuando hay algo que listar.
    if (typeof error.stdout === "string" && error.stdout.trim())
      return error.stdout;
    throw error;
  }
}

const failures = [];
for (const [name, entry] of Object.entries(JSON.parse(outdated() || "{}"))) {
  if (entry.current !== entry.wanted)
    failures.push(`${name}: instalada ${entry.current}, hay ${entry.wanted}`);
  else if (!(name in HELD))
    failures.push(`${name}: instalada ${entry.current}, hay ${entry.latest}`);
  else
    console.log(
      `${name} ${entry.current} retenido (última ${entry.latest}): ${HELD[name]}`,
    );
}
if (failures.length > 0) {
  console.error(failures.join("\n"));
  process.exit(1);
}
