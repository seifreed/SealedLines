//! Preparación de la compilación de la aplicación de escritorio.

/// Un manifiesto de escritorio no válido detiene la compilación con su causa.
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&["dispatch", "report_ui_error"]),
        ),
    )?;
    Ok(())
}
