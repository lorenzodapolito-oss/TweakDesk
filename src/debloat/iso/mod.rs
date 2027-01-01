//! Crea una ISO di Windows 11 modificata: copia la ISO, applica le voci a ogni edizione scelta,
//! pulisce `boot.wim`, scrive il file di risposte e ricostruisce la ISO avviabile (IMAPI o oscdimg).
//! Non integra driver.
//!
//! Struttura: questo file contiene i tipi pubblici, la validazione del piano e l'orchestrazione
//! (`build`, `stop_and_clean`). Le operazioni su WIM/DISM sono in `image`, la creazione della ISO
//! e gli strumenti del Windows ADK in `create`. I test sono in `tests`.

mod create;
mod image;
#[cfg(test)]
mod tests;

use create::*;
pub use create::{adk_install, find_oscdimg, ADK_PAGE};
use image::*;

use crate::clean::sys::Sys;
use crate::debloat::apply::Kind;
use crate::debloat::catalog::{items_for, Item};
use crate::debloat::paths;
use crate::debloat::ps::run as ps;
use crate::debloat::target::ps_quote;
use crate::debloat::unattend;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
    Max,
    Fast,
    None,
    /// Formato ESD (`install.esd`): il più piccolo, molto lento da creare.
    Esd,
}

impl Compression {
    pub const ALL: [Compression; 4] = [
        Compression::Max,
        Compression::Fast,
        Compression::None,
        Compression::Esd,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Compression::Max => "Massima (WIM)",
            Compression::Fast => "Veloce (WIM)",
            Compression::None => "Nessuna (WIM, molto grande)",
            Compression::Esd => "ESD (il più piccolo, molto lento)",
        }
    }
    fn arg(self) -> &'static str {
        match self {
            Compression::Max => "max",
            Compression::Fast => "fast",
            Compression::None => "none",
            Compression::Esd => "recovery",
        }
    }
}

/// Cosa produce alla fine: una ISO avviabile pronta da masterizzare/scrivere su chiavetta,
/// oppure solo il file install.wim (o install.esd) con le voci già applicate, senza costruire
/// nessuna ISO: in questo caso il metodo di creazione ISO e oscdimg non servono.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Iso,
    Wim,
}

impl Output {
    pub const ALL: [Output; 2] = [Output::Iso, Output::Wim];
    pub fn label(self) -> &'static str {
        match self {
            Output::Iso => "ISO avviabile",
            Output::Wim => "Solo install.wim / install.esd (niente ISO)",
        }
    }
}

/// Come si crea il file .iso finale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsoMethod {
    /// Strumento già dentro Windows (IMAPI): niente da scaricare.
    Imapi,
    /// `oscdimg.exe` del Windows ADK.
    Oscdimg,
}

impl IsoMethod {
    pub const ALL: [IsoMethod; 2] = [IsoMethod::Imapi, IsoMethod::Oscdimg];
    pub fn label(self) -> &'static str {
        match self {
            IsoMethod::Imapi => "Strumento di Windows (IMAPI, senza ADK)",
            IsoMethod::Oscdimg => "oscdimg del Windows ADK",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edition {
    pub index: u32,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub iso_in: PathBuf,
    /// La ISO finale (`Output::Iso`) o il file install.wim/install.esd (`Output::Wim`).
    pub iso_out: PathBuf,
    pub output: Output,
    /// Cartella di lavoro: ci vuole spazio per circa 3 volte la ISO.
    pub work: PathBuf,
    /// Indici delle edizioni da tenere.
    pub editions: Vec<u32>,
    /// Id delle voci del catalogo da applicare.
    pub items: Vec<String>,
    pub compression: Compression,
    /// Aggiornamenti (.msu / .cab) da integrare in ogni edizione, prima delle voci del catalogo.
    pub updates: Vec<PathBuf>,
    /// Pulisce `boot.wim` (componenti superati) e salta i controlli di TPM/RAM nell'installazione.
    pub boot_clean: bool,
    pub boot_bypass: bool,
    /// Tiene in `boot.wim` solo l'indice 2 (Setup).
    pub boot_setup_only: bool,
    /// Toglie dalla ISO file inutili (autorun, support, lingue non scelte).
    pub delete_files: bool,
    pub keep_langs: Vec<String>,
    pub compact_registry: bool,
    pub unattend: Option<unattend::Options>,
    pub method: IsoMethod,
    /// Serve solo con `IsoMethod::Oscdimg` e come ripiego se IMAPI non riesce.
    pub oscdimg: PathBuf,
    /// Cancella la cartella di lavoro alla fine.
    pub delete_work: bool,
}

const WORK_SUB: &str = "TweakDesk-ISO";

/// Attesa tra un tentativo e l'altro di cancellare la cartella di lavoro in
/// `stop_and_clean`, se il primo fallisce. Zero nei test: sarebbe solo tempo perso.
#[cfg(test)]
const CLEAN_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(0);

#[cfg(not(test))]
const CLEAN_RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(2);

pub fn parse_editions(out: &str) -> Vec<Edition> {
    out.lines()
        .filter_map(|l| {
            let (i, n) = l.trim().split_once('|')?;
            Some(Edition {
                index: i.trim().parse().ok()?,
                name: n.trim().to_string(),
            })
        })
        .collect()
}

/// Lettera dell'unità dopo `Mount-DiskImage`.
pub fn parse_drive_letter(out: &str) -> Option<char> {
    let l = out.lines().map(str::trim).rfind(|l| !l.is_empty())?;
    let mut it = l.chars();
    let c = it.next()?;
    (it.next().is_none() && c.is_ascii_alphabetic()).then(|| c.to_ascii_uppercase())
}

pub fn selected_items(ids: &[String]) -> Result<Vec<&'static Item>, String> {
    let mut v = Vec::new();
    for id in ids {
        let i = items_for(true)
            .find(|i| i.id == id)
            .ok_or_else(|| format!("Voce sconosciuta o non valida per la ISO: {id}"))?;
        v.push(i);
    }
    Ok(v)
}

pub fn validate(p: &Plan) -> Result<(), String> {
    let is_ext = |path: &Path, e: &str| {
        path.extension()
            .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(e))
    };
    if !p.iso_in.is_file() || !is_ext(&p.iso_in, "iso") {
        return Err("Scegli il file .iso di Windows 11".into());
    }
    let want_ext = match p.output {
        Output::Iso => "iso",
        Output::Wim if p.compression == Compression::Esd => "esd",
        Output::Wim => "wim",
    };
    if !is_ext(&p.iso_out, want_ext) {
        return Err(format!("Il file di uscita deve finire con .{want_ext}"));
    }
    if p.iso_out
        .parent()
        .filter(|d| !d.as_os_str().is_empty() && d.is_dir())
        .is_none()
    {
        return Err("La cartella della ISO di uscita non esiste".into());
    }
    if p.iso_out.exists() {
        return Err(format!(
            "{} esiste già: scegli un altro nome (non lo sovrascrivo)",
            p.iso_out.display()
        ));
    }
    if p.iso_out == p.iso_in {
        return Err("La ISO di uscita non può essere quella di partenza".into());
    }
    if !p.work.is_dir() {
        return Err("La cartella di lavoro non esiste".into());
    }
    if p.editions.is_empty() {
        return Err("Scegli almeno un'edizione da tenere".into());
    }
    // Con IMAPI l'ADK non serve: oscdimg, se c'è, fa solo da ripiego.
    if p.output == Output::Iso && p.method == IsoMethod::Oscdimg && !p.oscdimg.is_file() {
        return Err(
            "oscdimg.exe non trovato: installa il Windows ADK (Deployment Tools) o indica il file"
                .into(),
        );
    }
    for u in &p.updates {
        if !u.is_file() || !(is_ext(u, "msu") || is_ext(u, "cab")) {
            return Err(format!(
                "{}: non è un file .msu o .cab esistente",
                u.display()
            ));
        }
    }
    selected_items(&p.items)?;
    if let Some(u) = &p.unattend {
        unattend::validate(u)?;
    }
    Ok(())
}

/// Spazio minimo per lavorare: copia della ISO, nuova immagine e ISO di uscita (tre volte la
/// ISO), più le immagini montate e i file temporanei di DISM, che non dipendono da quella.
/// È una soglia sotto la quale non si parte, non una garanzia che basti.
fn min_work_space(iso_size: u64) -> u64 {
    iso_size.saturating_mul(3).saturating_add(10_000_000_000)
}

fn drive_label(name: &str) -> String {
    let s: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(16)
        .collect();
    if s.is_empty() {
        "WIN11".into()
    } else {
        s
    }
}

/// Elenca le edizioni dentro una ISO (la monta e la smonta).
/// Se il messaggio di errore di PowerShell/DISM parla di privilegi, lo rende chiaro.
fn friendly_privilege_error(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("privilegi elevati") || l.contains("elevation") || l.contains("accesso negato") {
        "Servono i permessi di amministratore: chiudi TweakDesk e riaprilo con «Esegui come amministratore».".into()
    } else {
        e
    }
}

pub fn list_editions(sys: &dyn Sys, iso: &Path) -> Result<Vec<Edition>, String> {
    let q = ps_quote(&iso.to_string_lossy());
    let letter = parse_drive_letter(
        &ps(
            sys,
            &format!(
                "$i = Mount-DiskImage -ImagePath {q} -PassThru; ($i | Get-Volume).DriveLetter"
            ),
        )
        .map_err(friendly_privilege_error)?,
    )
    .ok_or("Non riesco a leggere la lettera dell'unità della ISO")?;
    let script = format!(
        "$w = '{letter}:\\sources\\install.wim'; if (-not (Test-Path -LiteralPath $w)) {{ $w = '{letter}:\\sources\\install.esd' }}; \
         Get-WindowsImage -ImagePath $w | ForEach-Object {{ \"$($_.ImageIndex)|$($_.ImageName)\" }}"
    );
    let r = ps(sys, &script).map_err(friendly_privilege_error);
    let _ = ps(
        sys,
        &format!("Dismount-DiskImage -ImagePath {q} | Out-Null"),
    );
    let list = parse_editions(&r?);
    if list.is_empty() {
        return Err("Nessuna edizione trovata nella ISO".into());
    }
    Ok(list)
}

/// Esegue tutto. `log` riceve i passaggi.
pub fn build(sys: &dyn Sys, plan: &Plan, log: &mut dyn FnMut(Kind, &str)) -> Result<(), String> {
    validate(plan)?;
    if !sys.is_admin() {
        return Err(
            "Servono i permessi di amministratore (riavvia TweakDesk come amministratore)".into(),
        );
    }
    let root = paths::safe_root(&plan.work);
    if root != plan.work {
        log(
            Kind::Warn,
            &format!(
                "La cartella di lavoro ha spazi, accenti o è troppo lunga: uso {}",
                root.display()
            ),
        );
        fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    }
    let work = root.join(WORK_SUB);
    paths::check_work(&work)?;
    let iso = work.join("iso");
    let _ = dism(sys, &["/Cleanup-Wim"]);
    if work.exists() {
        fs::remove_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    }
    // Dopo aver tolto la lavorazione precedente, che altrimenti risulterebbe spazio occupato.
    let iso_size = fs::metadata(&plan.iso_in).map(|m| m.len()).unwrap_or(0);
    paths::check_space(sys, &root, min_work_space(iso_size)).map_err(|e| {
        format!("{e}. È il minimo stimato: con aggiornamenti o più edizioni ne può servire di più")
    })?;
    fs::create_dir_all(&iso).map_err(|e| format!("{}: {e}", iso.display()))?;

    log(Kind::Info, "Monto la ISO e copio i file…");
    let q = ps_quote(&plan.iso_in.to_string_lossy());
    let letter = parse_drive_letter(
        &ps(
            sys,
            &format!(
                "$i = Mount-DiskImage -ImagePath {q} -PassThru; ($i | Get-Volume).DriveLetter"
            ),
        )
        .map_err(friendly_privilege_error)?,
    )
    .ok_or("Non riesco a leggere la lettera dell'unità della ISO")?;
    let copy = format!(
        "robocopy '{letter}:\\' {} /E /NFL /NDL /NJH /NJS /NC /NS /NP | Out-Null; if ($LASTEXITCODE -ge 8) {{ exit 1 }} else {{ exit 0 }}",
        ps_quote(&iso.to_string_lossy())
    );
    let copied = ps(sys, &copy);
    let _ = ps(
        sys,
        &format!("Dismount-DiskImage -ImagePath {q} | Out-Null"),
    );
    copied
        .map_err(friendly_privilege_error)
        .map_err(|e| format!("Copia della ISO non riuscita: {e}"))?;
    // I file copiati dalla ISO sono di sola lettura.
    let _ = sys.run(
        "attrib",
        &["-R", &format!("{}\\*", iso.display()), "/S", "/D"],
    );

    let r = process(sys, plan, &iso, &work, log);
    if let Err(e) = r {
        let _ = dism(sys, &["/Cleanup-Wim"]);
        return Err(e);
    }
    match plan.output {
        Output::Iso => {
            log(Kind::Info, "Creo la ISO avviabile…");
            build_iso_file(sys, plan, &iso, log)?;
        }
        Output::Wim => {
            let name = if plan.compression == Compression::Esd {
                "install.esd"
            } else {
                "install.wim"
            };
            let produced = iso.join("sources").join(name);
            log(Kind::Info, &format!("Copio {name}…"));
            fs::copy(&produced, &plan.iso_out)
                .map_err(|e| format!("{}: {e}", plan.iso_out.display()))?;
            if fs::metadata(&plan.iso_out).map(|m| m.len()).unwrap_or(0) == 0 {
                let _ = fs::remove_file(&plan.iso_out);
                return Err(format!("{name} non è stato creato"));
            }
        }
    }
    if plan.delete_work {
        let _ = fs::remove_dir_all(&work);
    }
    let fatto = plan
        .iso_out
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().to_string());
    log(
        Kind::Ok,
        &format!("{fatto} pronto: {}", plan.iso_out.display()),
    );
    Ok(())
}

/// Ferma una creazione ISO rimasta bloccata (visto in un registro reale: `dism.exe` restava
/// in attesa su un blocco file che non si risolveva da solo) e ripulisce tutto, così si può
/// riprovare senza dover chiudere TweakDesk: `dism.exe`/`oscdimg.exe` vengono fermati a forza,
/// ogni immagine WIM rimasta montata viene scartata, la ISO se è ancora montata viene smontata,
/// e la cartella di lavoro viene cancellata.
///
/// Funziona anche mentre una creazione è ancora in corso su un altro thread: fermare questi
/// processi fa sì che la chiamata bloccante in attesa del loro output torni subito (con un
/// errore), così quel thread finisce da solo invece di restare bloccato.
pub fn stop_and_clean(sys: &dyn Sys, plan: &Plan, log: &mut dyn FnMut(Kind, &str)) {
    // Quello che di solito resta davvero bloccato non è dism.exe (mount/unmount sono
    // veloci), ma uno script di TweakDesk in corso (Get-AppxProvisionedPackage,
    // Get-WindowsCapability, Get-WindowsOptionalFeature...), in attesa di un blocco file che
    // non si risolve da solo. Lo riconosciamo dagli stessi argomenti che usiamo sempre noi
    // (-NoProfile -NonInteractive, vedi run_ps): una sessione aperta dall'utente (terminale,
    // VS Code...) non li ha quasi mai insieme, quindi non viene toccata.
    if let Ok(out) = ps(
        sys,
        "$p = @(Get-CimInstance Win32_Process -Filter \"Name='powershell.exe'\" | Where-Object { $_.CommandLine -like '*-NoProfile*' -and $_.CommandLine -like '*-NonInteractive*' }); foreach ($x in $p) { Stop-Process -Id $x.ProcessId -Force -ErrorAction SilentlyContinue }; Write-Output $p.Count",
    ) {
        if out.trim() != "0" && !out.trim().is_empty() {
            log(Kind::Info, "Script di TweakDesk rimasti bloccati: fermati");
        }
    }
    for exe in ["dism.exe", "oscdimg.exe"] {
        if sys.run("taskkill", &["/F", "/T", "/IM", exe]).is_ok() {
            log(Kind::Info, &format!("{exe}: fermato"));
        }
    }
    match dism(sys, &["/Cleanup-Wim"]) {
        Ok(_) => log(Kind::Ok, "Immagini montate rimaste aperte: scartate"),
        Err(e) => log(Kind::Warn, &format!("Pulizia DISM non riuscita: {e}")),
    }
    let q = ps_quote(&plan.iso_in.to_string_lossy());
    let _ = ps(
        sys,
        &format!("Dismount-DiskImage -ImagePath {q} | Out-Null"),
    );
    let root = paths::safe_root(&plan.work);
    let work = root.join(WORK_SUB);
    if work.exists() {
        // Un processo appena fermato può restare per un istante aggrappato alla cartella
        // (l'antivirus che lo stava scandendo, per esempio): un paio di tentativi con una
        // breve attesa bastano di solito.
        let mut result = fs::remove_dir_all(&work);
        for _ in 0..2 {
            if result.is_ok() {
                break;
            }
            std::thread::sleep(CLEAN_RETRY_DELAY);
            result = fs::remove_dir_all(&work);
        }
        match result {
            Ok(()) => log(
                Kind::Ok,
                &format!("Cartella di lavoro cancellata: {}", work.display()),
            ),
            Err(e) => log(
                Kind::Warn,
                &format!("Cartella di lavoro non cancellata: {e}"),
            ),
        }
    }
    log(Kind::Info, "Pronto per riprovare.");
}
