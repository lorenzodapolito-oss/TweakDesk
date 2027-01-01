//! Operazioni su `install.wim` e `boot.wim` con DISM (mount, export, aggiornamenti, voci) e
//! sostituzione dei file. Usato dall'orchestrazione in `iso/mod.rs`.

use super::*;
use crate::clean::sys::Sys;
use crate::debloat::apply::{self, Kind};
use crate::debloat::catalog::{Act, Item};
use crate::debloat::paths;
use crate::debloat::target::{join_rel, Target};
use crate::debloat::unattend;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

/// Pausa subito dopo aver montato l'immagine, prima di iniziare ad applicare le voci. Visto
/// in più registri reali: un antivirus o l'indicizzazione di Windows possono restare per
/// diversi secondi a scandire i file appena estratti dal mount, bloccando ogni accesso con
/// "Impossibile accedere al file. Il file è utilizzato da un altro processo" anche dopo i
/// tentativi automatici già previsti in apply.rs. Aspettare un momento prima di cominciare
/// riduce quante voci lo incontrano. Zero nei test: sarebbe solo tempo perso, la logica non
/// cambia.
#[cfg(test)]
const MOUNT_SETTLE_DELAY: std::time::Duration = std::time::Duration::from_millis(0);

#[cfg(not(test))]
const MOUNT_SETTLE_DELAY: std::time::Duration = std::time::Duration::from_secs(8);

pub(super) fn dism(sys: &dyn Sys, args: &[&str]) -> Result<String, String> {
    sys.run("dism", args)
}

pub(super) fn unmount(sys: &dyn Sys, dir: &Path, commit: bool) -> Result<(), String> {
    let d = format!("/MountDir:{}", dir.display());
    dism(
        sys,
        &[
            "/Unmount-Image",
            &d,
            if commit { "/Commit" } else { "/Discard" },
        ],
    )
    .map(|_| ())
}

pub(super) fn mount(sys: &dyn Sys, wim: &Path, index: u32, dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    dism(
        sys,
        &[
            "/Mount-Image",
            &format!("/ImageFile:{}", wim.display()),
            &format!("/Index:{index}"),
            &format!("/MountDir:{}", dir.display()),
        ],
    )
    .map(|_| ())
}

pub(super) fn export(
    sys: &dyn Sys,
    src: &Path,
    index: u32,
    dest: &Path,
    comp: Compression,
) -> Result<(), String> {
    dism(
        sys,
        &[
            "/Export-Image",
            &format!("/SourceImageFile:{}", src.display()),
            &format!("/SourceIndex:{index}"),
            &format!("/DestinationImageFile:{}", dest.display()),
            &format!("/Compress:{}", comp.arg()),
        ],
    )
    .map(|_| ())
}

/// Esporta un indice di `boot.wim`. Il 2 è il programma di installazione: va segnato come
/// avviabile (`/Bootable`), altrimenti nel file nuovo nessuna immagine lo è e la ISO non parte.
fn export_boot(sys: &dyn Sys, src: &Path, index: u32, dest: &Path) -> Result<(), String> {
    let source = format!("/SourceImageFile:{}", src.display());
    let number = format!("/SourceIndex:{index}");
    let target = format!("/DestinationImageFile:{}", dest.display());
    let compress = format!("/Compress:{}", Compression::Max.arg());
    let mut args = vec!["/Export-Image", &source, &number, &target, &compress];
    if index == 2 {
        args.push("/Bootable");
    }
    dism(sys, &args).map(|_| ())
}

/// Sostituisce `old` con `new`. L'originale viene prima spostato da parte (`.tdbak`): se la
/// sostituzione fallisce, si rimette com'era, così non resta mai senza nessuno dei due file.
/// Prima veniva cancellato subito: un errore dopo quel punto perdeva boot.wim/install.wim.
pub(super) fn replace_file(new: &Path, old: &Path) -> Result<(), String> {
    if !new.is_file() {
        return Err(format!("File non creato: {}", new.display()));
    }
    let bak = old.with_extension("tdbak");
    let had_old = old.exists();
    if had_old {
        if bak.exists() {
            fs::remove_file(&bak).map_err(|e| format!("{}: {e}", bak.display()))?;
        }
        fs::rename(old, &bak).map_err(|e| format!("{}: {e}", old.display()))?;
    }
    let moved = fs::rename(new, old).or_else(|_| {
        fs::copy(new, old)
            .map(|_| ())
            .and_then(|()| fs::remove_file(new))
    });
    match moved {
        Ok(()) => {
            if had_old {
                let _ = fs::remove_file(&bak);
            }
            Ok(())
        }
        Err(e) => {
            if had_old {
                let _ = fs::rename(&bak, old);
            }
            Err(format!("{}: {e}", old.display()))
        }
    }
}

/// Scrive nel registro di Setup le chiavi che saltano i controlli di TPM, Secure Boot, RAM…
/// Ogni scrittura deve riuscire, e anche lo scaricamento del ramo: altrimenti è un errore.
fn bypass_checks(sys: &dyn Sys, dir: &Path) -> Result<(), String> {
    let hive = join_rel(dir, "Windows\\System32\\config\\SYSTEM");
    sys.run("reg", &["load", "HKLM\\zTD_BOOT", &hive.to_string_lossy()])?;
    let written = [
        ("BypassTPMCheck", "Setup\\LabConfig"),
        ("BypassSecureBootCheck", "Setup\\LabConfig"),
        ("BypassRAMCheck", "Setup\\LabConfig"),
        ("BypassCPUCheck", "Setup\\LabConfig"),
        ("BypassStorageCheck", "Setup\\LabConfig"),
        ("AllowUpgradesWithUnsupportedTPMOrCPU", "Setup\\MoSetup"),
    ]
    .iter()
    .try_for_each(|(name, key)| {
        let full = format!("HKLM\\zTD_BOOT\\{key}");
        sys.run(
            "reg",
            &["add", &full, "/v", name, "/t", "REG_DWORD", "/d", "1", "/f"],
        )
        .map(|_| ())
        .map_err(|e| format!("boot.wim: {name} non scritto: {e}"))
    });
    // Il ramo va scaricato anche se una scrittura è fallita.
    let mut unloaded = Ok(());
    for attempt in 0..5 {
        unloaded = sys.run("reg", &["unload", "HKLM\\zTD_BOOT"]).map(|_| ());
        if unloaded.is_ok() {
            break;
        }
        if attempt < 4 {
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
    }
    written?;
    unloaded.map_err(|e| {
        format!("boot.wim: il registro non si scarica (HKLM\\zTD_BOOT): {e}. Riavvia il PC e riprova")
    })
}

/// Fa partire il programma di installazione precedente: quello nuovo di Windows 11 24H2+
/// si blocca se `install.wim` non contiene l'ambiente di ripristino (Winre.wim).
pub(super) fn use_legacy_setup(boot_dir: &Path) -> Result<(), String> {
    let sys32 = boot_dir.join("Windows").join("System32");
    fs::create_dir_all(&sys32).map_err(|e| format!("{}: {e}", sys32.display()))?;
    let f = sys32.join("winpeshl.ini");
    fs::write(
        &f,
        "[LaunchApps]\r\n%SYSTEMDRIVE%\\sources\\setup.exe, /legacy\r\n",
    )
    .map_err(|e| format!("{}: {e}", f.display()))
}

/// Modifica `boot.wim`: pulizia, salto dei controlli e, senza WinRE, vecchio Setup.
pub(super) fn process_boot(
    sys: &dyn Sys,
    plan: &Plan,
    iso: &Path,
    work: &Path,
    legacy_setup: bool,
    log: &mut dyn FnMut(Kind, &str),
) -> Result<(), String> {
    let boot = iso.join("sources").join("boot.wim");
    if !boot.is_file() {
        if legacy_setup {
            return Err("boot.wim non trovato: senza di esso la ISO senza WinRE non si installa".into());
        }
        log(Kind::Warn, "boot.wim non trovato: salto");
        return Ok(());
    }
    if !(legacy_setup || plan.boot_clean || plan.boot_bypass || plan.boot_setup_only) {
        return Ok(());
    }
    if legacy_setup || plan.boot_clean || plan.boot_bypass {
        let dir = work.join("mnt_boot");
        log(Kind::Info, "boot.wim: monto l'immagine Setup (indice 2)…");
        mount(sys, &boot, 2, &dir)?;
        let r: Result<(), String> = (|| {
            if legacy_setup {
                use_legacy_setup(&dir)?;
                log(
                    Kind::Ok,
                    "boot.wim: senza WinRE, l'installazione userà il programma precedente",
                );
            }
            if plan.boot_bypass {
                bypass_checks(sys, &dir)?;
                log(Kind::Ok, "boot.wim: controlli di installazione disattivati");
            }
            if plan.boot_clean {
                let img = format!("/Image:{}", dir.display());
                match dism(
                    sys,
                    &[
                        &img,
                        "/Cleanup-Image",
                        "/StartComponentCleanup",
                        "/ResetBase",
                    ],
                ) {
                    Ok(_) => log(Kind::Ok, "boot.wim: componenti superati puliti"),
                    Err(e) => log(Kind::Warn, &format!("boot.wim: pulizia non riuscita ({e})")),
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            let _ = unmount(sys, &dir, false);
            return Err(e);
        }
        unmount(sys, &dir, true)?;
    }
    // Senza pulizia né rimozione di indici non c'è niente da riesportare: il file salvato
    // allo smontaggio resta com'è, con la sua immagine di avvio.
    if !(plan.boot_clean || plan.boot_setup_only) {
        log(Kind::Ok, "boot.wim pronto");
        return Ok(());
    }
    let new = work.join("boot_new.wim");
    let _ = fs::remove_file(&new);
    let indexes: &[u32] = if plan.boot_setup_only { &[2] } else { &[1, 2] };
    for i in indexes {
        export_boot(sys, &boot, *i, &new)?;
    }
    replace_file(&new, &boot)?;
    log(Kind::Ok, "boot.wim pronto");
    Ok(())
}

/// Applica le voci a ogni edizione e riscrive `install.wim` (o `install.esd`).
/// Copia gli aggiornamenti in una cartella con nomi semplici (DISM non ama spazi e accenti).
/// I nomi originali restano quando sono semplici: i pacchetti «checkpoint» li usano.
pub(super) fn stage_updates(plan: &Plan, work: &Path) -> Result<Option<PathBuf>, String> {
    if plan.updates.is_empty() {
        return Ok(None);
    }
    let dir = work.join("upd");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (n, u) in plan.updates.iter().enumerate() {
        let dest = dir.join(paths::plain_file_name(u, n + 1));
        fs::copy(u, &dest).map_err(|e| format!("{}: {e}", u.display()))?;
    }
    Ok(Some(dir))
}

pub(super) fn add_updates(
    sys: &dyn Sys,
    mnt: &Path,
    upd: &Path,
    log: &mut dyn FnMut(Kind, &str),
) -> Result<(), String> {
    dism(
        sys,
        &[
            &format!("/Image:{}", mnt.display()),
            "/Add-Package",
            &format!("/PackagePath:{}", upd.display()),
        ],
    )?;
    log(Kind::Ok, "Aggiornamenti integrati");
    if let Err(e) = dism(
        sys,
        &[
            &format!("/Image:{}", mnt.display()),
            "/Cleanup-Image",
            "/StartComponentCleanup",
        ],
    ) {
        log(
            Kind::Warn,
            &format!("Pulizia dei componenti non riuscita: {e}"),
        );
    }
    Ok(())
}

/// Scrive il file di risposte dentro l'immagine montata, in `Windows\Panther\unattend.xml`:
/// Windows lo applica da sé alle fasi "specialize"/"oobeSystem" al primo avvio, senza
/// bisogno di un `autounattend.xml` sui supporti di avvio. Vale quindi anche creando solo
/// install.wim/install.esd, non solo con una ISO avviabile (dove in più viene copiato
/// anche nella radice, per la fase "windowsPE" letta durante la vera e propria Installazione).
///
/// Nota: il solo valore di registro «BypassNRO» non è più affidabile sulle build più
/// recenti di Windows 11 (Microsoft lo ha reso incostante/rimosso in alcune build); il file
/// di risposte con `HideOnlineAccountScreens`/l'account locale resta il metodo che le
/// community che fanno immagini personalizzate (es. NTLite) riportano come affidabile.
pub(super) fn write_panther_unattend(dir: &Path, u: &unattend::Options) -> Result<(), String> {
    let xml = unattend::generate(u)?;
    let panther = dir.join("Windows").join("Panther");
    fs::create_dir_all(&panther).map_err(|e| format!("{}: {e}", panther.display()))?;
    let f = panther.join("unattend.xml");
    fs::write(&f, xml).map_err(|e| format!("{}: {e}", f.display()))
}

/// Porta in testa le voci con /ResetBase (pulizia dei componenti superati): su un'immagine
/// offline, DISM rifiuta di farlo se nella stessa immagine sono già state disattivate
/// funzionalità o capacità non ancora "confermate" (errore 0x800f0806, "operazioni in
/// sospeso", visto in un registro reale subito dopo che la correzione del registro caricato
/// ha permesso a quelle disattivazioni di riuscire). Eseguirlo prima di toccare qualunque
/// funzionalità/capacità evita quel conflitto, perché a quel punto l'immagine è ancora
/// "pulita" rispetto a questa sessione.
pub(super) fn resetbase_first<'a>(items: &[&'a Item]) -> Vec<&'a Item> {
    let (mut first, mut rest): (Vec<&Item>, Vec<&Item>) = items
        .iter()
        .copied()
        .partition(|i| i.acts.iter().any(|a| matches!(a, Act::ResetBase)));
    // servizi e attività dopo app e funzionalità, che possono portarne via alcuni
    rest.sort_by_key(|i| {
        i.acts
            .iter()
            .any(|a| matches!(a, Act::Svc { .. } | Act::Task(_)))
    });
    first.extend(rest);
    first
}

pub(super) fn process_install(
    sys: &dyn Sys,
    plan: &Plan,
    iso: &Path,
    work: &Path,
    items: &[&Item],
    log: &mut dyn FnMut(Kind, &str),
) -> Result<bool, String> {
    let sources = iso.join("sources");
    let wim = sources.join("install.wim");
    let esd = sources.join("install.esd");
    // Immagine di partenza e indici validi al suo interno.
    let (src, indexes): (PathBuf, Vec<u32>) = if wim.is_file() {
        (wim.clone(), plan.editions.clone())
    } else if esd.is_file() {
        log(
            Kind::Info,
            "install.esd: converto le edizioni scelte in WIM…",
        );
        let tmp = work.join("install_da_esd.wim");
        let _ = fs::remove_file(&tmp);
        for i in &plan.editions {
            export(sys, &esd, *i, &tmp, Compression::Max)?;
        }
        let n = u32::try_from(plan.editions.len()).unwrap_or(0);
        (tmp, (1..=n).collect())
    } else {
        return Err("install.wim / install.esd non trovato nella ISO".into());
    };

    let upd = stage_updates(plan, work)?;
    let mut no_winre = false;
    for (n, idx) in indexes.iter().enumerate() {
        let dir = work.join(format!("mnt_{idx}"));
        log(
            Kind::Info,
            &format!("Edizione {} di {}: monto l'immagine…", n + 1, indexes.len()),
        );
        mount(sys, &src, *idx, &dir)?;
        log(
            Kind::Info,
            "Aspetto qualche secondo (antivirus o indicizzazione di Windows che scandiscono i file appena estratti)…",
        );
        std::thread::sleep(MOUNT_SETTLE_DELAY);
        if let Some(u) = &upd {
            log(
                Kind::Info,
                "Integro gli aggiornamenti (può richiedere molto tempo)…",
            );
            if let Err(e) = add_updates(sys, &dir, u, log) {
                let _ = unmount(sys, &dir, false);
                return Err(format!("Aggiornamenti non integrati: {e}"));
            }
        }
        let target = Target::offline(&dir);
        let ordered = resetbase_first(items);
        let (rep, _undo) = apply::apply(&ordered, &target, sys, log);
        log(
            Kind::Info,
            &format!(
                "Voci: {} fatte, {} senza effetto, {} fallite",
                rep.done, rep.skipped, rep.failed
            ),
        );
        let sys32 = dir.join("Windows").join("System32");
        no_winre |= sys32.is_dir() && !sys32.join("Recovery").join("Winre.wim").is_file();
        if plan.compact_registry {
            match apply::compact_hives(&target, sys, work) {
                Ok(c) => log(Kind::Ok, &format!("Registro compattato ({c} rami)")),
                Err(e) => log(Kind::Warn, &format!("Registro non compattato: {e}")),
            }
        }
        if let Some(u) = &plan.unattend {
            match write_panther_unattend(&dir, u) {
                Ok(()) => log(
                    Kind::Ok,
                    "File di risposte scritto dentro l'immagine (Windows\\Panther\\unattend.xml)",
                ),
                Err(e) => log(
                    Kind::Warn,
                    &format!("File di risposte non scritto nell'immagine: {e}"),
                ),
            }
        }
        log(
            Kind::Info,
            "Salvo le modifiche (può richiedere alcuni minuti)…",
        );
        if let Err(e) = unmount(sys, &dir, true) {
            let _ = unmount(sys, &dir, false);
            return Err(format!("Salvataggio non riuscito: {e}"));
        }
    }

    let new_name = if plan.compression == Compression::Esd {
        "install_new.esd"
    } else {
        "install_new.wim"
    };
    let new = work.join(new_name);
    let _ = fs::remove_file(&new);
    log(
        Kind::Info,
        "Riscrivo l'immagine con la compressione scelta…",
    );
    for idx in &indexes {
        export(sys, &src, *idx, &new, plan.compression)?;
    }
    let dest = if plan.compression == Compression::Esd {
        esd.clone()
    } else {
        wim.clone()
    };
    // Prima la sostituzione (se non riesce resta l'originale), poi via l'altro formato.
    replace_file(&new, &dest)?;
    let other = if dest == wim { &esd } else { &wim };
    if other.exists() {
        fs::remove_file(other).map_err(|e| format!("{}: {e}", other.display()))?;
    }
    if src != wim && src != esd {
        let _ = fs::remove_file(&src); // WIM temporaneo ricavato da install.esd
    }
    log(
        Kind::Ok,
        &format!(
            "{} pronto",
            dest.file_name()
                .map_or(String::new(), |n| n.to_string_lossy().to_string())
        ),
    );
    Ok(no_winre)
}

/// Toglie file inutili dalla radice della ISO.
pub fn delete_iso_files(iso: &Path, keep_langs: &[String]) -> Vec<String> {
    let mut removed = Vec::new();
    let auto = iso.join("autorun.inf");
    if auto.is_file() && fs::remove_file(&auto).is_ok() {
        removed.push("autorun.inf".to_string());
    }
    let support = iso.join("support");
    if support.is_dir() && fs::remove_dir_all(&support).is_ok() {
        removed.push("support".to_string());
    }
    let Ok(re) = Regex::new(r"^[A-Za-z]{2,3}-[A-Za-z]{2,4}$") else {
        return removed;
    };
    if let Ok(rd) = fs::read_dir(iso.join("sources")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if re.is_match(&name)
                && e.path().is_dir()
                && !keep_langs.iter().any(|k| k.eq_ignore_ascii_case(&name))
                && fs::remove_dir_all(e.path()).is_ok()
            {
                removed.push(format!("sources\\{name}"));
            }
        }
    }
    removed
}

/// Tutto tranne copia della ISO iniziale e creazione della ISO finale (provabile senza Windows).
pub fn process(
    sys: &dyn Sys,
    plan: &Plan,
    iso: &Path,
    work: &Path,
    log: &mut dyn FnMut(Kind, &str),
) -> Result<(), String> {
    let items = selected_items(&plan.items)?;
    let no_winre = process_install(sys, plan, iso, work, &items, log)?;
    if plan.output != Output::Iso {
        if no_winre {
            log(
                Kind::Warn,
                "L'immagine non ha WinRE: su Windows 11 24H2+ il programma di installazione nuovo si blocca. Crea il file .iso, oppure durante l'installazione scegli «Versione precedente del programma di installazione».",
            );
        }
        // boot.wim, i file da togliere e autounattend.xml riguardano solo una ISO avviabile.
        return Ok(());
    }
    process_boot(sys, plan, iso, work, no_winre, log)?;
    if plan.delete_files {
        let removed = delete_iso_files(iso, &plan.keep_langs);
        log(
            Kind::Ok,
            &format!("File inutili tolti dalla ISO: {}", removed.len()),
        );
    }
    if let Some(u) = &plan.unattend {
        let xml = unattend::generate(u)?;
        let f = iso.join("autounattend.xml");
        fs::write(&f, xml).map_err(|e| format!("{}: {e}", f.display()))?;
        log(Kind::Ok, "File di risposte scritto (autounattend.xml)");
    }
    Ok(())
}
