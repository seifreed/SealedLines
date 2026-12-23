//! Lo que el lector puede hacer ahora con su expediente. Cada permiso sale de
//! la misma comprobación que ejecuta la operación correspondiente: quien lo
//! enseña no decide nada.
use super::ViewerCase;
use crate::VisibleLine;

/// Por qué se puede, o no, pedir la posición anterior a una visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviousStatus {
    /// Existe en el recibo y sigue privada.
    Eligible,
    /// La línea visible es la primera del recibo: no hay anterior.
    Start,
    /// La anterior ya está a la vista.
    Visible,
}

/// «Pedir el anterior» de una línea visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Previous {
    /// Posición de la línea visible.
    pub position: u16,
    /// Si la anterior se puede pedir y por qué.
    pub status: PreviousStatus,
    /// Posición que se pediría, solo si [`ViewerCase::make_request`] la
    /// aceptaría ahora.
    pub request: Option<u16>,
}

/// Lo que el lector puede hacer ahora, posición a posición.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permissions {
    /// Posiciones privadas cuya petición se aceptaría.
    pub requestable: Vec<u16>,
    /// «Pedir el anterior» de cada línea visible, en orden.
    pub previous: Vec<Previous>,
    /// Posiciones pedidas cuya petición se puede cancelar.
    pub cancellable: Vec<u16>,
    /// Posiciones pedidas cuya petición se puede reactivar.
    pub reactivable: Vec<u16>,
}

impl ViewerCase {
    /// Lo que este expediente admite ahora: qué se puede pedir, cancelar y
    /// reactivar, y qué pasa con la anterior a cada línea visible.
    pub fn permissions(&self) -> Permissions {
        let asked = || self.requests.keys().copied();
        let mut permissions = Permissions {
            requestable: Vec::new(),
            previous: Vec::new(),
            cancellable: asked()
                .filter(|position| self.check_cancel(*position).is_ok())
                .collect(),
            reactivable: asked()
                .filter(|position| self.check_reactivate(*position).is_ok())
                .collect(),
        };
        for line in self.visible_lines() {
            match line {
                VisibleLine::Private { position } => {
                    if self.check_request(position).is_ok() {
                        permissions.requestable.push(position);
                    }
                }
                VisibleLine::Revealed { position, .. } => {
                    permissions.previous.push(self.previous_of(position));
                }
            }
        }
        permissions
    }
    /// La posición anterior a una visible: la que hay justo antes en el
    /// recibo, si la hay.
    fn previous_of(&self, position: u16) -> Previous {
        let before = position.checked_sub(1).filter(|before| *before >= 1);
        let status = match before {
            None => PreviousStatus::Start,
            Some(before) if self.lines.contains_key(&before) => PreviousStatus::Visible,
            Some(_) => PreviousStatus::Eligible,
        };
        Previous {
            position,
            status,
            request: before.filter(|before| self.check_request(*before).is_ok()),
        }
    }
}
