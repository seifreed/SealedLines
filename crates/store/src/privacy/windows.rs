//! Lista de control de acceso de Windows: solo el usuario del proceso accede.
//!
//! Todas las llamadas a la API de Windows del almacén están en este archivo.
use super::{LOG_TARGET, PrivacyError};
use std::{os::windows::ffi::OsStrExt, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, LocalFree},
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        },
        DACL_SECURITY_INFORMATION, GetTokenInformation, PROTECTED_DACL_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, SetFileSecurityW, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

/// Deja el archivo o la carpeta accesible solo para el usuario del proceso,
/// sin heredar permisos de la carpeta que lo contiene.
pub(crate) fn restrict(path: &Path) -> Result<(), PrivacyError> {
    grant_owner_only(path).inspect_err(record)
}

/// Deja constancia de la API que impidió restringir el acceso, sin la ruta.
fn record(error: &PrivacyError) {
    if let PrivacyError::Restrict { step } = error {
        tracing::warn!(
            target: LOG_TARGET,
            event_name = "privacy.restrict_failed",
            step,
            "No se pudo restringir el acceso al archivo o carpeta"
        );
    }
}

fn failed(step: &'static str) -> PrivacyError {
    PrivacyError::Restrict { step }
}

fn grant_owner_only(path: &Path) -> Result<(), PrivacyError> {
    let name = wide_path(path)?;
    let user = token_user(&ProcessToken::open()?)?;
    let descriptor = Descriptor::owner_only(&sid_text(&user)?)?;
    descriptor.apply(&name)
}

/// Ruta en UTF-16 terminada en cero, como la esperan las API de Windows.
fn wide_path(path: &Path) -> Result<Vec<u16>, PrivacyError> {
    let mut name: Vec<u16> = path.as_os_str().encode_wide().collect();
    if name.contains(&0) {
        return Err(failed("path"));
    }
    name.push(0);
    Ok(name)
}

/// Token de acceso del proceso; se cierra al soltarlo.
struct ProcessToken(HANDLE);

impl ProcessToken {
    fn open() -> Result<Self, PrivacyError> {
        let mut token = ptr::null_mut();
        // SAFETY: `GetCurrentProcess` entrega un pseudomanejador siempre válido
        // y `token` es un destino válido donde la API escribe el manejador.
        let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
        if opened == 0 {
            return Err(failed("open_process_token"));
        }
        Ok(Self(token))
    }
}

impl Drop for ProcessToken {
    fn drop(&mut self) {
        // SAFETY: el manejador procede de `OpenProcessToken`, sigue abierto y
        // solo se cierra aquí, una vez.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// El `TOKEN_USER` del proceso tal como lo deja
/// `GetTokenInformation(TokenUser)`: la estructura al principio de un búfer
/// con su alineación, seguida del SID al que apunta. Solo lo construye
/// [`token_user`], que garantiza aquello de lo que depende leerlo: la API lo
/// rellenó con éxito y en él cabe al menos la estructura.
struct TokenUserBuffer(Vec<usize>);

/// Lee el `TOKEN_USER` del proceso en un búfer alineado para interpretarlo en sitio.
fn token_user(token: &ProcessToken) -> Result<TokenUserBuffer, PrivacyError> {
    let mut needed = 0;
    // SAFETY: el token está abierto; con búfer nulo y tamaño cero la API solo
    // escribe en `needed` el tamaño que hace falta.
    unsafe {
        GetTokenInformation(token.0, TokenUser, ptr::null_mut(), 0, &mut needed);
    }
    let bytes = usize::try_from(needed).map_err(|_| failed("token_size"))?;
    // Un tamaño menor que la estructura (o cero, si la consulta falló) no
    // puede contener un `TOKEN_USER`: no se llega a interpretar.
    if bytes < size_of::<TOKEN_USER>() {
        return Err(failed("token_size"));
    }
    let mut buffer = vec![0usize; bytes.div_ceil(size_of::<usize>())];
    // SAFETY: el token está abierto y `buffer` ofrece al menos `needed` bytes
    // escribibles, que es el tamaño que se declara a la API.
    let read = unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    };
    if read == 0 {
        return Err(failed("token_information"));
    }
    Ok(TokenUserBuffer(buffer))
}

/// Identificador de seguridad del usuario, en su forma de texto (`S-1-…`).
fn sid_text(token_user: &TokenUserBuffer) -> Result<String, PrivacyError> {
    // SAFETY: un `TokenUserBuffer` solo existe si `GetTokenInformation(TokenUser)`
    // dejó un `TOKEN_USER` al principio del búfer, que mide al menos lo que
    // esa estructura y, por ser de `usize`, tiene la alineación de un
    // puntero, la que ella exige; la referencia no sobrevive al búfer.
    let user = unsafe { &*token_user.0.as_ptr().cast::<TOKEN_USER>() };
    let mut sid = ptr::null_mut();
    // SAFETY: `user.User.Sid` apunta a un SID válido dentro del búfer, que
    // `token_user` sigue teniendo prestado, y `sid` es un destino válido
    // para el puntero que reserva la API.
    let converted = unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid) };
    if converted == 0 {
        return Err(failed("sid_to_string"));
    }
    // SAFETY: tras el éxito `sid` apunta a una cadena UTF-16 terminada en cero
    // reservada por la API: se lee hasta ese cero, se copia y se libera una
    // sola vez con `LocalFree`, sin volver a usar el puntero.
    let text = unsafe {
        let mut length = 0;
        while *sid.add(length) != 0 {
            length += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(sid, length));
        LocalFree(sid.cast());
        text
    };
    Ok(text)
}

/// Descriptor de seguridad reservado por la API; se libera al soltarlo.
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    /// Lista protegida (no hereda) con una única entrada: control total para
    /// el usuario, heredable por lo que contenga la carpeta.
    fn owner_only(sid_text: &str) -> Result<Self, PrivacyError> {
        let sddl: Vec<u16> = format!("D:P(A;OICI;FA;;;{sid_text})")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut descriptor = ptr::null_mut();
        // SAFETY: `sddl` termina en cero y vive durante la llamada; `descriptor`
        // es un destino válido y la API admite un puntero nulo para el tamaño.
        let converted = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                ptr::null_mut(),
            )
        };
        if converted == 0 {
            return Err(failed("security_descriptor"));
        }
        Ok(Self(descriptor))
    }

    fn apply(&self, name: &[u16]) -> Result<(), PrivacyError> {
        // SAFETY: `name` termina en cero (`wide_path`) y el descriptor sigue
        // reservado hasta que `self` se suelte.
        let changed = unsafe {
            SetFileSecurityW(
                name.as_ptr(),
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                self.0,
            )
        };
        if changed == 0 {
            return Err(failed("set_file_security"));
        }
        Ok(())
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: el descriptor lo reservó la API con éxito y solo se libera
        // aquí, una vez.
        unsafe {
            LocalFree(self.0);
        }
    }
}

#[cfg(test)]
mod tests;
