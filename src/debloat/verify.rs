//! «Verifica debloat»: controlla sul Windows in uso le voci scelte, con lo script
//! `scripts/controlla-tweakdesk.ps1` incluso nel programma. Legge soltanto.

use crate::clean::sys::Sys;
use crate::debloat::apply::Kind;
use std::fs;
use std::path::{Path, PathBuf};

const SCRIPT: &str = include_str!("../../scripts/controlla-tweakdesk.ps1");
const REPORT: &str = "controllo-tweakdesk.txt";

fn kind_of(line: &str) -> Kind {
    if line.starts_with("[APPLICATA]") {
        Kind::Ok
    } else if line.starts_with("[NON APPLICATA]") {
        Kind::Err
    } else if line.starts_with("[PARZIALE]") || line.starts_with("[NON VERIFICABILE]") {
        Kind::Warn
    } else {
        Kind::Info
    }
}

/// Esegue il controllo delle voci `ids` e scrive il resoconto in `dir`.
/// Restituisce il percorso del resoconto e le sue righe.
pub fn run(sys: &dyn Sys, ids: &[&str], dir: &Path) -> Result<(PathBuf, Vec<(Kind, String)>), String> {
    if ids.is_empty() {
        return Err("Spunta almeno una voce da verificare".into());
    }
    let script = dir.join("controlla-tweakdesk.ps1");
    let report = dir.join(REPORT);
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    fs::write(&script, SCRIPT).map_err(|e| format!("{}: {e}", script.display()))?;
    // un resoconto vecchio non deve passare per quello nuovo
    let _ = fs::remove_file(&report);
    let ran = sys.run(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.to_string_lossy(),
            "-Solo",
            &ids.join(","),
            "-Resoconto",
            &report.to_string_lossy(),
        ],
    );
    let _ = fs::remove_file(&script);
    ran?;
    let text = fs::read_to_string(&report)
        .map_err(|e| format!("resoconto non creato ({}): {e}", report.display()))?;
    let lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(|l| (kind_of(l), l.to_string()))
        .collect();
    Ok((report, lines))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clean::sys::fake::FakeSys;

    #[test]
    fn runs_the_script_on_the_chosen_items_and_reads_the_report() {
        let dir = std::env::temp_dir().join(format!("tdverify_{}", std::process::id()));
        let sys = FakeSys::default();
        let out = dir.join(REPORT);
        sys.hooks.borrow_mut().push((
            "-Solo".into(),
            Box::new(move |_| {
                fs::write(&out, "\u{feff}[APPLICATA] a\r\n[NON APPLICATA] b\r\n").unwrap();
            }),
        ));
        let (_, lines) = run(&sys, &["xbox", "news"], &dir).unwrap();
        assert_eq!(
            lines,
            [
                (Kind::Ok, "[APPLICATA] a".to_string()),
                (Kind::Err, "[NON APPLICATA] b".to_string())
            ]
        );
        assert!(sys.commands.borrow()[0].contains("-Solo xbox,news"));
        assert!(run(&sys, &[], &dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
