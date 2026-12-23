import type { ReactNode } from "react";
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
  return (
    <Modal title={title} onCancel={onCancel}>
      {children}
      <div className="actions">
        <button onClick={onCancel}>Volver</button>
        {onCodes && <button onClick={onCodes}>Mostrar como códigos</button>}
        <button className="primary" onClick={onConfirm}>
          Confirmar
        </button>
      </div>
    </Modal>
  );
}
