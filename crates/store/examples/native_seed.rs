//! Almacenes vacíos para ensayo nativo aislado; nunca usa el identificador de producción.
use sealedlines_app::{
    Mode,
    ports::OpenStore,
    session::{Access, open_or_create},
    test_support::Watching,
};
use sealedlines_store::VaultGate;
use std::{io::Write, path::PathBuf};
use zeroize::Zeroizing;

/// Crea el almacén del modo con la frase del ensayo o, sin `confirmation`,
/// abre el que ya existe.
fn open(
    gate: &VaultGate,
    mode: Mode,
    confirmation: Option<Zeroizing<String>>,
) -> Result<OpenStore, Box<dyn std::error::Error>> {
    let phrase = Zeroizing::new(String::from(PHRASE));
    // El ensayo no tiene ventana ni sesión que vigilar.
    open_or_create(&Access::over(gate, &Watching), mode, phrase, confirmation)
        .map_err(|error| format!("No se pudo preparar el almacén: {error:?}").into())
}

/// Frase pública, exclusiva de este ensayo de desarrollo.
const PHRASE: &str = "frase pública exclusiva del ensayo nativo";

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
    // Los crea y los reabre como la aplicación: con el caso de uso, que deja
    // cada almacén con su registro de guarda.
    let confirmation = || Zeroizing::new(String::from(PHRASE));
    let gate = VaultGate::new(root);
    for mode in Mode::ALL {
        drop(open(&gate, mode, Some(confirmation()))?);
        let store = open(&gate, mode, None)?;
        assert_eq!(store.mode(), mode);
    }
    writeln!(
        std::io::stdout(),
        "Dos almacenes ficticios vacíos comprobados. No contienen casos ni claves de emisión."
    )?;
    Ok(())
}
