//! Lo que las pruebas miran de un expediente de emisión y producción no
//! necesita. Solo existe con la característica `testing`.
use super::SourceCase;
use crate::test_support::{FormatVersion, ReceiptLayout};

impl FormatVersion for SourceCase {
    fn format_version(&self) -> u8 {
        self.version
    }
}

impl ReceiptLayout for SourceCase {
    fn first_position(&self) -> u16 {
        self.offset + 1
    }
    fn receipt_positions(&self) -> u16 {
        self.total
    }
}
