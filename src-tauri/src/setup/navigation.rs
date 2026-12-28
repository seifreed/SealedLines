use tauri::Url;

/// Puerto del servidor de desarrollo de la interfaz (`devUrl` de
/// `tauri.conf.json`).
pub(super) const DEV_SERVER_PORT: u16 = 1420;

/// La vista web solo navega dentro de la propia aplicación (y, al
/// desarrollar, al servidor local de la interfaz).
pub(super) fn local_navigation() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::<tauri::Wry>::new("local-navigation")
        .on_navigation(|_, url| navigation_allowed(url, cfg!(debug_assertions)))
        .build()
}

/// Direcciones a las que puede navegar la vista web: el origen con el que
/// Tauri sirve la interfaz empaquetada (`tauri://localhost` en macOS y
/// Linux, `http://tauri.localhost` en Windows) y, solo en una compilación de
/// desarrollo, el servidor local de la interfaz. El origen se compara
/// entero. Todo lo demás, sea la red o un archivo del equipo, se rechaza.
pub(super) fn navigation_allowed(url: &Url, development: bool) -> bool {
    match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) | ("http", Some("tauri.localhost"), None) => true,
        ("http", Some("127.0.0.1"), Some(DEV_SERVER_PORT)) => development,
        _ => false,
    }
}
