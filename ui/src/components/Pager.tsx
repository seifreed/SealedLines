import { useMessages } from "../i18n/I18nProvider";
import { hasNextPage } from "../lib/rules";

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
  const t = useMessages().pager;
  return (
    <div className="actions">
      <button disabled={page === 0} onClick={() => onPage(page - 1)}>
        {previous}
      </button>
      {showNumber && <span>{t.page(page + 1)}</span>}
      <button disabled={!hasNextPage(count)} onClick={() => onPage(page + 1)}>
        {next}
      </button>
    </div>
  );
}
