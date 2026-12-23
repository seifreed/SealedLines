import type { ReactNode } from "react";
import { useMessages } from "../i18n/I18nProvider";
import { Modal } from "./Modal";

/** Confirmación explícita de una acción, con la variante de códigos si existe. */
export function ConfirmDialog({
  title,
  children,
  onConfirm,
  onCodes,
  onCancel,
}: {
  title: string;
  children: ReactNode;
  onConfirm: () => void;
  onCodes?: (() => void) | undefined;
  onCancel: () => void;
}) {
  const t = useMessages().confirm;
  return (
    <Modal title={title} onCancel={onCancel}>
      {children}
      <div className="actions">
        <button onClick={onCancel}>{t.back}</button>
        {onCodes && <button onClick={onCodes}>{t.codes}</button>}
        <button className="primary" onClick={onConfirm}>
          {t.accept}
        </button>
      </div>
    </Modal>
  );
}
