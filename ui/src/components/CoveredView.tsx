/** Sustituye todo el contenido mientras la ventana no tiene el foco. */
export function CoveredView({ onUncover }: { onUncover: () => void }) {
  return (
    <main>
      <h1>Vista cubierta</h1>
      <p>
        Vuelve a esta ventana para continuar. El almacén se bloquea por
        inactividad y por eventos del sistema.
      </p>
      <button onClick={onUncover}>Volver a esta vista</button>
    </main>
  );
}
