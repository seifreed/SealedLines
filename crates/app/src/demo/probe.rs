//! Lo que las pruebas miran del ejemplo ficticio y producción no necesita.
//! Solo existe con la característica `testing`.
use super::Demo;
use crate::test_support::DemoFiles;

impl DemoFiles for Demo {
    fn files(&self) -> Vec<&[u8]> {
        self.deliveries().map(Vec::as_slice).collect()
    }
    fn source(&self) -> &sealedlines_protocol::SourceCase {
        &self.source
    }
}
