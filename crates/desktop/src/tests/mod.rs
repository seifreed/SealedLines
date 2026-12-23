use super::*;
use crate::payload::*;
use sealedlines_app::{
    OperationId, Reservation,
    phrase::Phrase,
    ports::{ExchangeFiles, StoreGate},
    test_support::{FakeClock, MemoryGate},
};
use sealedlines_diagnostics::testing::{capture, capture_lines, named};
use sealedlines_diagnostics::{Config, Format};
use sealedlines_protocol::{
    Decision, FrozenLine, Operation, SourceCase,
    codes::{self, Matrix},
    test_support::{Document, FormatVersion as _, SystemTimed as _, issue_v1, read_document},
    transcript::ImportError,
};
use sealedlines_store::{DiskFiles, VaultGate};
use serde_json::Value;
use std::collections::BTreeSet;
use std::{cell::RefCell, collections::VecDeque};
use std::{path::PathBuf, time::Duration};
use tracing::level_filters::LevelFilter;
use zeroize::Zeroizing;

/// Una frase tal como la lleva una acción.
fn secret(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.to_owned())
}

mod camera;
mod catalogue;
mod desk;
mod probe;
mod recorder;
mod screens;
use {camera::*, catalogue::*, desk::*, recorder::*, screens::*};

mod actions;
mod demo;
mod diagnostics;
mod exchange;
mod format;
mod importing;
mod messages;
mod panic_duress;
mod ports;
mod projection;
mod qr;
mod refusals;
mod session;
mod stage;
