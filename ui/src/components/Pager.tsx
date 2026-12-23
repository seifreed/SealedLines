/** Filas por página que devuelve el núcleo: una página llena puede tener otra. */
export const PAGE_SIZE = 100;

/** Paginación de una lista del núcleo. `page` empieza en cero. */
export function Pager({
  page,
  count,
  previous,
  next,
  showNumber = false,
  onPage,
}: {
  page: number;
  /** Filas de la página actual. */
  count: number;
  previous: string;
  next: string;
  showNumber?: boolean;
  onPage: (page: number) => void;
}) {
  return (
    <div className="actions">
      <button disabled={page === 0} onClick={() => onPage(page - 1)}>
        {previous}
      </button>
      {showNumber && <span>Página {page + 1}</span>}
      <button disabled={count < PAGE_SIZE} onClick={() => onPage(page + 1)}>
        {next}
      </button>
    </div>
  );
}
