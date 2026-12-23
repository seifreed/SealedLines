use std::path::Path;

pub(crate) fn directory(path: &Path) -> Result<(), ()> {
    // Solo el paso y el tipo de error de E/S: la ruta nunca se registra.
    let failed = |step: &'static str, error: std::io::Error| {
        tracing::warn!(
            event_name = "privacy.directory_failed",
            step,
            error_type = ?error.kind(),
            "No se pudo preparar la carpeta privada"
        );
    };
    std::fs::create_dir_all(path).map_err(|e| failed("create", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| failed("permissions", e))?;
    }
    #[cfg(windows)]
    restrict(path)?;
    Ok(())
}

/// Deja constancia de la API que impidió restringir el acceso, sin la ruta.
#[cfg(windows)]
fn restrict_failed(step: &'static str) -> Result<(), ()> {
    tracing::warn!(
        event_name = "privacy.restrict_failed",
        step,
        "No se pudo restringir el acceso al archivo o carpeta"
    );
    Err(())
}

#[cfg(windows)]
pub(crate) fn restrict(path: &Path) -> Result<(), ()> {
    use std::{os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, LocalFree},
        Security::{
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            },
            DACL_SECURITY_INFORMATION, GetTokenInformation, PROTECTED_DACL_SECURITY_INFORMATION,
            SetFileSecurityW, TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut name: Vec<u16> = path.as_os_str().encode_wide().collect();
    if name.contains(&0) {
        return restrict_failed("path");
    }
    name.push(0);
    // Los búferes están alineados; LocalFree y CloseHandle liberan los recursos de estas APIs.
    unsafe {
        let mut token = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return restrict_failed("open_process_token");
        }
        let mut needed = 0;
        GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut needed);
        if needed == 0 {
            CloseHandle(token);
            return restrict_failed("token_size");
        }
        let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
        let read = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        );
        CloseHandle(token);
        if read == 0 {
            return restrict_failed("token_information");
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut sid = ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut sid) == 0 {
            return restrict_failed("sid_to_string");
        }
        let mut length = 0;
        while *sid.add(length) != 0 {
            length += 1;
        }
        let sid_text = String::from_utf16_lossy(std::slice::from_raw_parts(sid, length));
        LocalFree(sid.cast());
        let sddl: Vec<u16> = format!("D:P(A;OICI;FA;;;{sid_text})")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut descriptor = ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut descriptor,
            ptr::null_mut(),
        ) == 0
        {
            return restrict_failed("security_descriptor");
        }
        let changed = SetFileSecurityW(
            name.as_ptr(),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            descriptor,
        );
        LocalFree(descriptor);
        if changed == 0 {
            return restrict_failed("set_file_security");
        }
    }
    Ok(())
}
