//! La lista de control de acceso que deja `restrict`, leída después con las
//! herramientas del propio sistema: lo que se afirma es lo que Windows dice
//! que quedó, no lo que el código pidió (auditoría 8, B4).
use super::*;
use std::process::Command;

/// Variable con la que la ruta llega a PowerShell sin pasar por su sintaxis.
const PATH_VARIABLE: &str = "SEALEDLINES_TEST_PATH";

/// Ejecuta una expresión de PowerShell sobre `path` y devuelve lo que escribe.
fn powershell(expression: &str, path: &Path) -> String {
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", expression])
        .env(PATH_VARIABLE, path)
        .output()
        .expect("PowerShell disponible");
    assert!(
        output.status.success(),
        "PowerShell falló: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Identificador de seguridad del usuario de la prueba, según el sistema.
fn current_sid() -> String {
    let user = "[System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value";
    powershell(user, Path::new("."))
}

/// Una entrada de la lista: tipo, marcas de herencia, derechos y a quién.
#[derive(Debug, PartialEq, Eq)]
struct Entry {
    kind: String,
    flags: String,
    rights: String,
    sid: String,
}

/// La lista discrecional de `path`: sus marcas (`P` es «protegida») y sus
/// entradas, tal como las da el sistema en SDDL.
fn dacl(path: &Path) -> (String, Vec<Entry>) {
    let sddl = powershell(
        &format!("(Get-Acl -LiteralPath $env:{PATH_VARIABLE}).Sddl"),
        path,
    );
    // SDDL abrevia las cuentas conocidas (`LA` es el administrador local, que
    // es quien ejecuta las pruebas en algunos equipos): a quién va cada
    // entrada se pide aparte, con el identificador completo y en el mismo orden.
    let holders = powershell(
        &format!(
            "(Get-Acl -LiteralPath $env:{PATH_VARIABLE}).GetAccessRules($true, $true, \
             [System.Security.Principal.SecurityIdentifier]) | \
             ForEach-Object {{ $_.IdentityReference.Value }}"
        ),
        path,
    );
    let holders: Vec<&str> = holders.lines().map(str::trim).collect();
    let (_, list) = sddl.split_once("D:").expect("lista discrecional");
    let (flags, entries) = list.split_once('(').unwrap_or((list, ""));
    let entries: Vec<&str> = entries
        .split('(')
        .filter(|entry| !entry.is_empty())
        .collect();
    assert_eq!(entries.len(), holders.len(), "entradas y titulares: {sddl}");
    let entries = entries
        .into_iter()
        .zip(holders)
        .map(|(entry, holder)| {
            let entry = entry.split(')').next().unwrap_or_default();
            let fields: Vec<&str> = entry.split(';').collect();
            assert_eq!(fields.len(), 6, "entrada inesperada: {entry}");
            Entry {
                kind: fields[0].to_owned(),
                flags: fields[1].to_owned(),
                rights: fields[2].to_owned(),
                sid: holder.to_owned(),
            }
        })
        .collect();
    (flags.to_owned(), entries)
}

/// El identificador que usa `restrict` es el del usuario del proceso.
#[test]
fn sid_of_the_process_is_the_one_the_system_reports() {
    let token = ProcessToken::open().unwrap();
    let user = token_user(&token).unwrap();
    assert_eq!(sid_text(&user).unwrap(), current_sid());
}

/// Una carpeta restringida queda con la lista protegida (no hereda de quien
/// la contiene) y una sola entrada: control total para el usuario, que
/// heredan los archivos y carpetas que contenga.
#[test]
fn restricted_folder_is_protected_and_grants_only_its_user() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("almacenes");
    std::fs::create_dir(&folder).unwrap();
    restrict(&folder).unwrap();
    let (flags, entries) = dacl(&folder);
    assert!(flags.contains('P'), "lista sin proteger: {flags}");
    assert_eq!(
        entries,
        [Entry {
            kind: "A".into(),
            flags: "OICI".into(),
            rights: "FA".into(),
            sid: current_sid(),
        }]
    );
}

/// Lo que se crea dentro de la carpeta restringida hereda esa única entrada:
/// nadie más recibe acceso por otra vía.
#[test]
fn file_created_in_a_restricted_folder_inherits_only_its_user() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("almacenes");
    std::fs::create_dir(&folder).unwrap();
    restrict(&folder).unwrap();
    let file = folder.join("nuevo.db");
    std::fs::write(&file, b"contenido ficticio").unwrap();
    let (_, entries) = dacl(&file);
    assert_eq!(entries.len(), 1, "{entries:?}");
    let entry = &entries[0];
    assert_eq!((entry.kind.as_str(), entry.rights.as_str()), ("A", "FA"));
    assert_eq!(entry.sid, current_sid());
    assert!(entry.flags.contains("ID"), "entrada no heredada: {entry:?}");
}

/// Un archivo restringido fuera de una carpeta restringida deja de heredar
/// lo que tuviera: solo su usuario, con control total.
#[test]
fn restricted_file_is_protected_and_grants_only_its_user() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("almacen.db");
    std::fs::write(&file, b"contenido ficticio").unwrap();
    restrict(&file).unwrap();
    let (flags, entries) = dacl(&file);
    assert!(flags.contains('P'), "lista sin proteger: {flags}");
    assert_eq!(entries.len(), 1, "{entries:?}");
    let entry = &entries[0];
    assert_eq!((entry.kind.as_str(), entry.rights.as_str()), ("A", "FA"));
    assert_eq!(entry.sid, current_sid());
    assert!(!entry.flags.contains("ID"), "entrada heredada: {entry:?}");
}

/// Restringir lo que no existe falla y dice en qué paso, sin la ruta.
#[test]
fn restricting_a_missing_path_fails_at_the_last_step() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("ausente");
    assert_eq!(
        restrict(&missing),
        Err(PrivacyError::Restrict {
            step: "set_file_security"
        })
    );
}
