import type { ReactNode } from "react";

/** Aspecto del título cuando no es el titular grande de una pantalla. */
const LOOKS = {
  display: undefined,
  section: "title-section",
  plain: "title-plain error",
} as const;

/**
 * Título único de una pantalla: su `h1`. Recibe el foco al llegar a la
 * pantalla, sin entrar en el orden de tabulación.
 */
export function ScreenTitle({
  look = "display",
  children,
}: {
  look?: keyof typeof LOOKS;
  children: ReactNode;
}) {
  return (
    <h1 tabIndex={-1} className={LOOKS[look]}>
      {children}
    </h1>
  );
}
