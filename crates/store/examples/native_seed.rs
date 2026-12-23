//! Almacenes vacíos para ensayo nativo aislado; nunca usa el identificador de producción.
use sealedlines_app::{Mode, phrase::Phrase, ports::StoreGate as _};
use sealedlines_store::VaultGate;
use std::{io::Write, path::PathBuf};
use zeroize::Zeroizing;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Falta directorio sintético")?,
    );
    if !root.is_absolute()
        || !root
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("org.sealedlines.synthetic-"))
    {
        return Err(
            "Solo se permite un identificador de ensayo org.sealedlines.synthetic-*".into(),
        );
    }
    std::fs::create_dir(&root)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))?;
    }
    let phrase = || {
        Phrase::new(Zeroizing::new(
            "frase pública exclusiva del ensayo nativo".into(),
        ))
    };
    let gate = VaultGate::new(root);
    for mode in Mode::ALL {
        drop(gate.create(mode, phrase()?)?);
        let store = gate.unlock(mode, phrase()?)?;
        assert_eq!(store.mode(), mode);
    }
    writeln!(
        std::io::stdout(),
        "Dos almacenes ficticios vacíos comprobados. No contienen casos ni claves de emisión."
    )?;
    Ok(())
}
