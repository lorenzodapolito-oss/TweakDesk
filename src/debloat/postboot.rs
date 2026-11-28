//! Riapplicazione persistente: ripropone a ogni avvio le voci scelte in "Applica", cosi'
//! se un aggiornamento di Windows ripristina qualcosa (un'app, un servizio, una chiave di
//! registro) viene rimesso a posto da solo, senza dover riaprire TweakDesk a mano. E'
//! l'equivalente, per un sistema gia' installato, del post-boot cleanup task che alcuni
//! strumenti di debloat delle ISO (es. tiny11options) applicano a un'immagine.
//!
//! Un'attivita' pianificata, eseguita come SYSTEM a ogni avvio (nessun prompt UAC, funziona
//! anche senza che nessuno abbia fatto l'accesso), rilancia l'eseguibile con
//! `--reapply <file>`: quel ramo (gestito da `main.rs` prima di aprire la finestra) applica
//! di nuovo la selezione salvata e esce, senza interfaccia grafica.

use crate::clean::sys::Sys;
use crate::debloat::apply::{self, Kind};
use crate::debloat::catalog::{items_for, Item};
use crate::debloat::target::Target;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const TASK_NAME: &str = "TweakDesk Riapplica";

const SELECTION_VERSION: u32 = 1;

/// Le voci scelte (per id) da riapplicare, salvate su file come JSON.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub version: u32,
    pub selected: HashMap<String, bool>,
}

impl Selection {
    pub fn new(selected: HashMap<String, bool>) -> Self {
        Self {
            version: SELECTION_VERSION,
            selected,
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|e| format!("{}: JSON non valido ({e})", path.display()))
    }
}

/// Voci del catalogo dal vivo scelte da `sel`, nell'ordine del catalogo stesso.
pub fn items_from_selection(sel: &Selection) -> Vec<&'static Item> {
    items_for(false)
        .filter(|i| sel.selected.get(i.id).copied().unwrap_or(false))
        .collect()
}

/// Riga di comando per l'attivita' pianificata: rilancia l'eseguibile con `--reapply <file>`.
/// Entrambi i percorsi tra virgolette: Task Scheduler non li divide altrimenti se contengono
/// spazi (es. "C:\Program Files\...").
fn task_command(exe: &Path, selection_file: &Path) -> String {
    format!(
        "\"{}\" --reapply \"{}\"",
        exe.display(),
        selection_file.display()
    )
}

/// Crea o aggiorna l'attivita' pianificata. Gira come SYSTEM (nessun utente deve avere fatto
/// l'accesso, nessun prompt UAC) con un ritardo di 2 minuti dall'avvio, cosi' non compete con
/// i servizi che partono in quella fase. `/F` sovrascrive una versione precedente.
pub fn install_task(sys: &dyn Sys, exe: &Path, selection_file: &Path) -> Result<(), String> {
    let cmd = task_command(exe, selection_file);
    sys.run(
        "schtasks",
        &[
            "/Create", "/F", "/TN", TASK_NAME, "/TR", &cmd, "/SC", "ONSTART", "/DELAY", "0002:00",
            "/RU", "SYSTEM", "/RL", "HIGHEST",
        ],
    )
    .map(|_| ())
}

/// Toglie l'attivita' pianificata. Non e' un errore se non esisteva gia' (per esempio perche'
/// non era mai stata attivata, o perche' questa funzione viene richiamata due volte): in quel
/// caso non chiama nemmeno `schtasks /Delete`, perche' fallirebbe comunque non trovandola.
pub fn remove_task(sys: &dyn Sys) -> Result<(), String> {
    if !is_task_installed(sys) {
        return Ok(());
    }
    sys.run("schtasks", &["/Delete", "/TN", TASK_NAME, "/F"])
        .map(|_| ())
}

pub fn is_task_installed(sys: &dyn Sys) -> bool {
    sys.run("schtasks", &["/Query", "/TN", TASK_NAME]).is_ok()
}

/// Rilanciato dall'attivita' pianificata (`--reapply <file>`, gestito da `main.rs`): applica
/// di nuovo la selezione salvata, scrive un log su file, e basta (nessuna finestra, nessun
/// file "Annulla": è una riapplicazione automatica, non una scelta manuale da poter
/// annullare con un pulsante).
pub fn run_silent(sys: &dyn Sys, selection_file: &Path, log_dir: &Path, now: &str) -> i32 {
    let sel = match Selection::load(selection_file) {
        Ok(s) => s,
        Err(_) => return 1,
    };
    let items = items_from_selection(&sel);
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let target = Target::online(PathBuf::from(root));
    let mut log_lines: Vec<(Kind, String)> = Vec::new();
    apply::apply_full(
        &items,
        &target,
        sys,
        &mut |k, m| log_lines.push((k, m.to_string())),
        &mut |_, _, _| {},
        &mut |_| {},
    );
    let log_file = log_dir.join(format!("riapplica-{now}.txt"));
    let _ = apply::save_log(&log_file, &log_lines);
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clean::sys::fake::FakeSys;

    #[test]
    fn selection_round_trips_through_json() {
        let dir = std::env::temp_dir().join(format!("td_postboot_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("riapplica.json");
        let mut m = HashMap::new();
        m.insert("ad_id".to_string(), true);
        m.insert("ext".to_string(), false);
        let sel = Selection::new(m);
        sel.save(&path).unwrap();
        assert_eq!(Selection::load(&path).unwrap(), sel);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_reports_the_path_on_a_missing_file() {
        let e = Selection::load(Path::new("C:\\non-esiste-di-sicuro.json")).unwrap_err();
        assert!(e.contains("non-esiste-di-sicuro.json"));
    }

    #[test]
    fn load_reports_invalid_json_without_panicking() {
        let dir = std::env::temp_dir().join(format!("td_postboot_bad_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("rotto.json");
        std::fs::write(&path, "{ non e' json valido").unwrap();
        assert!(Selection::load(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn items_from_selection_only_returns_checked_live_items() {
        let mut m = HashMap::new();
        m.insert("ad_id".to_string(), true);
        m.insert("ext".to_string(), false);
        let sel = Selection::new(m);
        let items = items_from_selection(&sel);
        assert!(items.iter().any(|i| i.id == "ad_id"));
        assert!(!items.iter().any(|i| i.id == "ext"));
    }

    #[test]
    fn items_from_selection_ignores_unknown_ids_without_failing() {
        let mut m = HashMap::new();
        m.insert("voce-mai-esistita".to_string(), true);
        let sel = Selection::new(m);
        assert!(items_from_selection(&sel).is_empty());
    }

    #[test]
    fn task_command_quotes_both_paths() {
        let cmd = task_command(
            Path::new("C:\\Program Files\\TweakDesk\\tweakdesk.exe"),
            Path::new("C:\\Program Files\\TweakDesk\\riapplica.json"),
        );
        assert_eq!(
            cmd,
            "\"C:\\Program Files\\TweakDesk\\tweakdesk.exe\" --reapply \"C:\\Program Files\\TweakDesk\\riapplica.json\""
        );
    }

    #[test]
    fn install_task_passes_the_expected_schtasks_arguments() {
        let sys = FakeSys::default();
        install_task(
            &sys,
            Path::new("C:\\td\\tweakdesk.exe"),
            Path::new("C:\\td\\riapplica.json"),
        )
        .unwrap();
        let cmd = sys.commands.borrow().last().cloned().expect("una chiamata");
        assert!(cmd.starts_with("schtasks "));
        assert!(cmd.contains("/Create"));
        assert!(cmd.contains(TASK_NAME));
        assert!(cmd.contains("ONSTART"));
        assert!(cmd.contains("SYSTEM"));
        assert!(cmd.contains("HIGHEST"));
    }

    #[test]
    fn remove_task_is_a_noop_when_the_task_is_not_installed() {
        let sys = FakeSys::default();
        // Fa fallire /Query: niente attivita' installata.
        sys.failing.borrow_mut().push("/Query".to_string());
        assert!(remove_task(&sys).is_ok());
        // Non deve nemmeno aver provato a cancellarla.
        assert!(!sys.commands.borrow().iter().any(|c| c.contains("/Delete")));
    }

    #[test]
    fn remove_task_deletes_an_installed_task() {
        let sys = FakeSys::default();
        // Default: /Query riesce (Ok) => is_task_installed() == true.
        assert!(remove_task(&sys).is_ok());
        assert!(sys
            .commands
            .borrow()
            .iter()
            .any(|c| c.contains("/Delete") && c.contains(TASK_NAME)));
    }

    #[test]
    fn is_task_installed_reflects_whether_query_succeeds() {
        let sys = FakeSys::default();
        assert!(is_task_installed(&sys));
        sys.failing.borrow_mut().push("/Query".to_string());
        assert!(!is_task_installed(&sys));
    }

    #[test]
    fn run_silent_returns_1_on_an_unreadable_selection_file() {
        let sys = FakeSys::default();
        let dir = std::env::temp_dir().join(format!("td_postboot_run_{}", std::process::id()));
        let code = run_silent(&sys, &dir.join("non-esiste.json"), &dir, "20260101-000000");
        assert_eq!(code, 1);
    }
}
