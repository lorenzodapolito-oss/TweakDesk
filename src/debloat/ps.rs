//! Esecuzione di PowerShell per tutto il debloat: un solo punto con gli argomenti usati ovunque.
//!
//! Ogni script di TweakDesk parte con `-NoProfile -NonInteractive`: è così che
//! `iso::stop_and_clean` riconosce (e ferma) quelli rimasti bloccati, senza toccare le sessioni
//! aperte dall'utente. Prima ogni modulo aveva una propria copia di questa funzione, e alcune
//! non avevano `-NonInteractive`, quindi il riconoscimento non le avrebbe mai trovate.

use crate::clean::sys::Sys;

pub fn run(sys: &dyn Sys, script: &str) -> Result<String, String> {
    sys.run(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
    )
}
