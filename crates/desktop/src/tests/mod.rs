use super::*;
use crate::payload::*;
use sealedlines_app::{
    OperationId, Reservation,
    phrase::Phrase,
    ports::{ExchangeFiles, Vaults},
    test_support::{FakeClock, FakeWatch, MemoryGate},
};
use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{Config, Format};
use sealedlines_protocol::{
    Decision, FrozenLine, Operation, SourceCase,
    codes::{self, Matrix},
    test_support::{
        Document, FormatVersion as _, SystemTimed as _, TestEntropy, issue_v1, read_document,
    },
    transcript::ImportError,
};
use sealedlines_qr::QrCodes;
use sealedlines_store::{DiskFiles, VaultGate};
use serde_json::Value;
use std::collections::BTreeSet;
use std::{cell::RefCell, collections::VecDeque};
use std::{path::PathBuf, time::Duration};
use tracing::level_filters::LevelFilter;
use zeroize::Zeroizing;

/// Los códigos que el adaptador real dibuja para un archivo de intercambio.
fn matrices(bytes: &[u8]) -> Result<Vec<Matrix>, codes::CodeError> {
    sealedlines_app::codes::draw(&QrCodes, bytes)
}

/// Una frase tal como la lleva una acción.
fn secret(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.to_owned())
}

mod camera;
mod catalogue;
mod desk;
mod probe;
mod recorder;
mod refusal_table;
mod said;
mod screens;
use {camera::*, catalogue::*, desk::*, recorder::*, screens::*};

mod actions;
mod asking;
mod before_dialogs;
mod coercion;
mod demo;
mod diagnostics;
mod exchange;
mod format;
mod guards;
mod importing;
mod kept_state;
mod left_behind;
mod messages;
mod output_names;
mod ports;
mod projection;
mod qr;
mod restores;
mod session;
mod stage;
mod undecided;
