//! Avance de una lectura por códigos, tal como lo miran las pruebas. Solo
//! existe con la característica `testing`: producción recibe el avance en el
//! resultado de cada trama.
use super::Assembler;
use crate::test_support::TransferProgress;

impl TransferProgress for Assembler {
    fn progress(&self) -> (usize, usize) {
        (self.received, self.transfer.map_or(0, |t| t.total))
    }
}
