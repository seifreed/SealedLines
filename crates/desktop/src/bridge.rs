//! Lo que cruza la frontera con la interfaz además de `Action` y `View`: los
//! avisos que el adaptador emite sin que se los pidan y las clases de fallo
//! que la interfaz puede notificar. Están aquí, con el resto del contrato
//! IPC, para que la prueba dorada los fije igual que las acciones.
use serde::Deserialize;

/// Aviso que el adaptador envía a la interfaz. Nunca lleva datos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiEvent {
    /// El núcleo ha bloqueado el almacén por su cuenta.
    PrivacyLock,
    /// La ventana debe cubrir su contenido.
    PrivacyCover,
    /// La ventana ha recuperado el foco y puede pedir que se descubra.
    PrivacyFocus,
    /// El estado ha cambiado: conviene sondear ya.
    VaultStatus,
}
impl UiEvent {
    /// Nombre con el que la interfaz escucha el aviso.
    pub fn name(self) -> &'static str {
        match self {
            Self::PrivacyLock => "privacy-lock",
            Self::PrivacyCover => "privacy-cover",
            Self::PrivacyFocus => "privacy-focus",
            Self::VaultStatus => "vault-status",
        }
    }
}

/// Clases de fallo que la interfaz puede notificar. La lista es cerrada y sin
/// campos: la vista web maneja cuerpos de mensajes y no debe poder escribir
/// texto libre en el registro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiErrorKind {
    /// Un componente falló al pintarse.
    Render,
    /// Excepción que nadie atendió.
    UnhandledError,
    /// Promesa rechazada que nadie atendió.
    UnhandledRejection,
    /// El núcleo rechazó una llamada.
    IpcRejected,
}
