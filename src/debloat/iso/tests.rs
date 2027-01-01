use super::*;
use crate::clean::engine::Env;
use crate::clean::sys::fake::FakeSys;
use crate::debloat::target::join_rel;
use std::collections::HashMap;

fn cat_item(id: &str) -> &'static Item {
    items_for(true).find(|i| i.id == id).unwrap()
}

#[test]
fn resetbase_first_moves_resetbase_before_everything_else() {
    let items = [
        cat_item("hyperv"),
        cat_item("telemetry"),
        cat_item("resetbase"),
    ];
    let refs: Vec<&Item> = items.to_vec();
    let ordered = resetbase_first(&refs);
    assert_eq!(ordered[0].id, "resetbase");
    // Le altre voci restano nello stesso ordine relativo fra loro.
    assert_eq!(ordered[1].id, "hyperv");
    assert_eq!(ordered[2].id, "telemetry");
}

#[test]
fn resetbase_first_does_nothing_when_there_is_no_resetbase() {
    let items = [cat_item("hyperv"), cat_item("telemetry")];
    let refs: Vec<&Item> = items.to_vec();
    let ordered = resetbase_first(&refs);
    assert_eq!(ordered[0].id, "hyperv");
    assert_eq!(ordered[1].id, "telemetry");
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tdiso_{}_{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn replace_file_swaps_content_and_leaves_no_backup() {
    let d = tmp("replace_ok");
    let old = d.join("boot.wim");
    let new = d.join("boot.new.wim");
    fs::write(&old, b"vecchio").unwrap();
    fs::write(&new, b"nuovo").unwrap();
    replace_file(&new, &old).unwrap();
    assert_eq!(fs::read(&old).unwrap(), b"nuovo");
    assert!(!new.exists());
    assert!(!d.join("boot.tdbak").exists());
}

#[test]
fn replace_file_keeps_old_when_new_is_missing() {
    let d = tmp("replace_missing");
    let old = d.join("boot.wim");
    fs::write(&old, b"vecchio").unwrap();
    assert!(replace_file(&d.join("mancante.wim"), &old).is_err());
    assert_eq!(fs::read(&old).unwrap(), b"vecchio");
}

fn touch(p: &Path) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, b"x").unwrap();
}

fn plan(d: &Path) -> Plan {
    touch(&d.join("in.iso"));
    touch(&d.join("oscdimg.exe"));
    fs::create_dir_all(d.join("lavoro")).unwrap();
    Plan {
        iso_in: d.join("in.iso"),
        iso_out: d.join("out.iso"),
        output: Output::Iso,
        work: d.join("lavoro"),
        editions: vec![6],
        items: vec!["news".into(), "ctx".into()],
        compression: Compression::Max,
        updates: Vec::new(),
        boot_clean: true,
        boot_bypass: true,
        boot_setup_only: true,
        delete_files: true,
        keep_langs: vec!["it-it".into(), "en-us".into()],
        compact_registry: false,
        unattend: Some(unattend::Options::default()),
        method: IsoMethod::Imapi,
        oscdimg: d.join("oscdimg.exe"),
        delete_work: true,
    }
}

/// Fa finta che DISM crei il file di destinazione.
fn hook_export(sys: &FakeSys) {
    sys.hooks.borrow_mut().push((
        "/Export-Image".into(),
        Box::new(|line: &str| {
            if let Some(i) = line.find("/DestinationImageFile:") {
                let rest = &line[i + "/DestinationImageFile:".len()..];
                let path = rest.split(" /").next().unwrap_or(rest);
                let _ = fs::write(path, b"nuovo");
            }
        }),
    ));
}

#[test]
fn parsers() {
    let e = parse_editions("1|Windows 11 Home\r\n6|Windows 11 Pro\r\nrumore\r\n");
    assert_eq!(e.len(), 2);
    assert_eq!(
        e[1],
        Edition {
            index: 6,
            name: "Windows 11 Pro".into()
        }
    );
    assert_eq!(parse_drive_letter("\r\nE\r\n"), Some('E'));
    assert_eq!(parse_drive_letter("errore lungo"), None);
    assert_eq!(parse_drive_letter(""), None);
}

#[test]
fn validation_rules() {
    let d = tmp("val");
    assert!(validate(&plan(&d)).is_ok());
    let bad = |f: &dyn Fn(&mut Plan)| {
        let mut p = plan(&d);
        f(&mut p);
        assert!(validate(&p).is_err());
    };
    bad(&|p| p.iso_in = d.join("manca.iso"));
    bad(&|p| p.iso_out = d.join("out.txt"));
    bad(&|p| p.iso_out = d.join("nuova/out.iso"));
    bad(&|p| p.work = d.join("non-esiste"));
    bad(&|p| p.editions.clear());
    bad(&|p| {
        p.method = IsoMethod::Oscdimg;
        p.oscdimg = d.join("no.exe");
    });
    bad(&|p| p.items = vec!["inventata".into()]);
    bad(&|p| p.items = vec!["power".into()]); // solo sistema installato
    bad(&|p| {
        p.unattend = Some(unattend::Options {
            account_name: "<x>".into(),
            ..unattend::Options::default()
        })
    });
    let mut p = plan(&d);
    touch(&p.iso_out);
    assert!(validate(&p).unwrap_err().contains("esiste già"));
    p.iso_out = p.iso_in.clone();
    assert!(validate(&p).is_err());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn stop_and_clean_kills_stops_discards_and_deletes_the_work_folder() {
    let d = tmp("stop");
    let p = plan(&d);
    let work = paths::safe_root(&p.work).join(WORK_SUB);
    fs::create_dir_all(work.join("mnt_6")).unwrap();
    fs::create_dir_all(work.join("iso")).unwrap();
    fs::write(work.join("iso").join("x"), b"x").unwrap();
    let sys = FakeSys::default();
    let mut lines = Vec::new();
    stop_and_clean(&sys, &p, &mut |k, m| lines.push((k, m.to_string())));
    let c = sys.commands.borrow().clone();
    assert!(c
        .iter()
        .any(|x| x.contains("taskkill") && x.contains("dism.exe")));
    assert!(c
        .iter()
        .any(|x| x.contains("taskkill") && x.contains("oscdimg.exe")));
    assert!(c.iter().any(|x| x.contains("/Cleanup-Wim")));
    assert!(c.iter().any(|x| x.contains("Dismount-DiskImage")));
    assert!(!work.exists(), "la cartella di lavoro deve sparire");
    assert!(lines.iter().any(|(_, m)| m.contains("dism.exe: fermato")));
    assert!(lines
        .iter()
        .any(|(_, m)| m.contains("Cartella di lavoro cancellata")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn stop_and_clean_stops_a_stuck_tweakdesk_powershell_script() {
    // Simuliamo uno script nostro (Get-AppxProvisionedPackage, ecc.) rimasto bloccato:
    // il comando Get-CimInstance/Stop-Process deve essere lanciato, e se riporta un
    // conteggio diverso da zero dobbiamo dirlo nel log.
    let d = tmp("stop_ps");
    let p = plan(&d);
    let sys = FakeSys::default();
    sys.responses
        .borrow_mut()
        .push(("-NonInteractive".to_string(), "1".to_string()));
    let mut lines = Vec::new();
    stop_and_clean(&sys, &p, &mut |k, m| lines.push((k, m.to_string())));
    let c = sys.commands.borrow().clone();
    assert!(c.iter().any(|x| x.contains("Get-CimInstance")
        && x.contains("-NoProfile")
        && x.contains("-NonInteractive")
        && x.contains("Stop-Process")));
    assert!(lines
        .iter()
        .any(|(_, m)| m.contains("Script di TweakDesk rimasti bloccati: fermati")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn stop_and_clean_does_not_fail_when_there_is_nothing_to_clean() {
    // Nessuna cartella di lavoro, nessun processo da fermare (FakeSys fa comunque finta
    // che taskkill riesca per default, ma qui conta solo che non vada in panico).
    let d = tmp("stop_vuoto");
    let p = plan(&d);
    let sys = FakeSys::default();
    let mut lines = Vec::new();
    stop_and_clean(&sys, &p, &mut |k, m| lines.push((k, m.to_string())));
    assert!(lines.iter().any(|(_, m)| m == "Pronto per riprovare."));
    let _ = fs::remove_dir_all(&d);
}

struct TestEnv(HashMap<String, String>);
impl Env for TestEnv {
    fn var(&self, n: &str) -> Option<String> {
        self.0.get(n).cloned()
    }
}

fn adk_env(d: &Path) -> TestEnv {
    TestEnv(
        [(
            "ProgramFiles(x86)".to_string(),
            d.join("pf").to_string_lossy().to_string(),
        )]
        .into(),
    )
}

fn oscdimg_path(d: &Path) -> PathBuf {
    join_rel(
            &d.join("pf"),
            "Windows Kits\\10\\Assessment and Deployment Kit\\Deployment Tools\\amd64\\Oscdimg\\oscdimg.exe",
        )
}

#[test]
fn adk_install_downloads_then_installs_only_deployment_tools() {
    let d = tmp("adk");
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    let dest = d.join("w").join("adksetup.exe");
    sys.hooks.borrow_mut().push((
        "Invoke-WebRequest".into(),
        Box::new(move |_| {
            let _ = fs::write(&dest, vec![0u8; 2_000_000]);
        }),
    ));
    let exe = oscdimg_path(&d);
    sys.hooks
        .borrow_mut()
        .push(("Start-Process".into(), Box::new(move |_| touch(&exe))));
    let p = adk_install(&sys, &adk_env(&d), &d.join("w"), &mut |_, _| {}).unwrap();
    assert!(p.ends_with("oscdimg.exe"));
    let c = sys.commands.borrow().clone();
    assert!(c[0].contains(ADK_URL) && c[0].contains("Invoke-WebRequest"));
    assert!(c[1].contains("OptionId.DeploymentTools") && c[1].contains("'/quiet'"));
    assert!(
        !d.join("w").join("adksetup.exe").exists(),
        "l'installer scaricato viene tolto"
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn adk_install_is_skipped_when_oscdimg_exists() {
    let d = tmp("adk2");
    touch(&oscdimg_path(&d));
    let sys = FakeSys::default();
    assert!(adk_install(&sys, &adk_env(&d), &d.join("w"), &mut |_, _| {}).is_ok());
    assert!(sys.commands.borrow().is_empty());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn adk_install_needs_admin_and_rejects_bad_downloads() {
    let d = tmp("adk3");
    let sys = FakeSys::default();
    assert!(
        adk_install(&sys, &adk_env(&d), &d.join("w"), &mut |_, _| {})
            .unwrap_err()
            .contains("amministratore")
    );
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    let dest = d.join("w").join("adksetup.exe");
    sys.hooks.borrow_mut().push((
        "Invoke-WebRequest".into(),
        Box::new(move |_| {
            let _ = fs::write(&dest, b"<html>errore</html>");
        }),
    ));
    let e = adk_install(&sys, &adk_env(&d), &d.join("w"), &mut |_, _| {}).unwrap_err();
    assert!(e.contains("non è valido"));
    assert!(!sys
        .commands
        .borrow()
        .iter()
        .any(|c| c.contains("Start-Process")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn delete_files_keeps_chosen_languages() {
    let d = tmp("del");
    touch(&d.join("autorun.inf"));
    touch(&d.join("support/x.txt"));
    touch(&d.join("sources/it-it/a.mui"));
    touch(&d.join("sources/en-US/a.mui"));
    touch(&d.join("sources/de-de/a.mui"));
    touch(&d.join("sources/install.wim"));
    touch(&d.join("sources/sxs/netfx.cab"));
    let r = delete_iso_files(&d, &["it-IT".into(), "en-us".into()]);
    assert_eq!(r.len(), 3);
    assert!(d.join("sources/it-it").exists() && d.join("sources/en-US").exists());
    assert!(!d.join("sources/de-de").exists());
    assert!(!d.join("autorun.inf").exists() && !d.join("support").exists());
    // Mai toccati: l'immagine e i sorgenti di .NET.
    assert!(d.join("sources/install.wim").exists());
    assert!(d.join("sources/sxs/netfx.cab").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn process_runs_the_whole_chain() {
    let d = tmp("proc");
    let p = plan(&d);
    let iso = d.join("iso");
    touch(&iso.join("sources/install.wim"));
    touch(&iso.join("sources/boot.wim"));
    touch(&iso.join("autorun.inf"));
    let work = d.join("w");
    fs::create_dir_all(&work).unwrap();
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    hook_export(&sys);
    let mut log = Vec::new();
    process(&sys, &p, &iso, &work, &mut |k, m| {
        log.push((k, m.to_string()))
    })
    .unwrap();
    let c = sys.commands.borrow().clone();
    let pos = |s: &str| c.iter().position(|x| x.contains(s)).unwrap_or(usize::MAX);
    assert!(pos("/Mount-Image /ImageFile:") < pos("/Unmount-Image"));
    assert!(c.iter().any(|x| x.contains("/Index:6")));
    assert!(c.iter().any(|x| x.contains("reg load HKLM\\zTD_SOFTWARE")));
    assert!(c
        .iter()
        .any(|x| x.contains("LabConfig") && x.contains("BypassTPMCheck")));
    assert!(c
        .iter()
        .any(|x| x.contains("/SourceIndex:2") && x.contains("boot")));
    assert!(!c
        .iter()
        .any(|x| x.contains("/SourceIndex:1") && x.contains("boot")));
    assert!(c.iter().any(|x| x.contains("/Compress:max")));
    assert!(iso.join("autounattend.xml").is_file());
    assert!(!iso.join("autorun.inf").exists());
    assert_eq!(fs::read(iso.join("sources/install.wim")).unwrap(), b"nuovo");
    assert_eq!(fs::read(iso.join("sources/boot.wim")).unwrap(), b"nuovo");
    assert!(log.iter().all(|(k, _)| *k != Kind::Err));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn esd_compression_replaces_wim_with_esd() {
    let d = tmp("esd");
    let mut p = plan(&d);
    p.compression = Compression::Esd;
    p.boot_clean = false;
    p.boot_bypass = false;
    p.boot_setup_only = false;
    p.unattend = None;
    let iso = d.join("iso");
    touch(&iso.join("sources/install.wim"));
    let work = d.join("w");
    fs::create_dir_all(&work).unwrap();
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    hook_export(&sys);
    process(&sys, &p, &iso, &work, &mut |_, _| {}).unwrap();
    assert!(iso.join("sources/install.esd").is_file());
    assert!(!iso.join("sources/install.wim").exists());
    assert!(sys
        .commands
        .borrow()
        .iter()
        .any(|x| x.contains("/Compress:recovery")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn esd_source_is_converted_first() {
    let d = tmp("esdsrc");
    let mut p = plan(&d);
    p.boot_clean = false;
    p.boot_bypass = false;
    p.boot_setup_only = false;
    p.unattend = None;
    p.editions = vec![4, 6];
    let iso = d.join("iso");
    touch(&iso.join("sources/install.esd"));
    let work = d.join("w");
    fs::create_dir_all(&work).unwrap();
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    hook_export(&sys);
    process(&sys, &p, &iso, &work, &mut |_, _| {}).unwrap();
    let c = sys.commands.borrow().clone();
    assert!(c
        .iter()
        .any(|x| x.contains("/SourceIndex:4") && x.contains("install.esd")));
    // Dopo la conversione le edizioni sono 1 e 2.
    assert!(c
        .iter()
        .any(|x| x.contains("/Mount-Image") && x.contains("/Index:1")));
    assert!(c
        .iter()
        .any(|x| x.contains("/Mount-Image") && x.contains("/Index:2")));
    assert!(iso.join("sources/install.wim").is_file());
    assert!(!iso.join("sources/install.esd").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn failed_unmount_discards_and_reports() {
    let d = tmp("fail");
    let p = plan(&d);
    let iso = d.join("iso");
    touch(&iso.join("sources/install.wim"));
    let work = d.join("w");
    fs::create_dir_all(&work).unwrap();
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    sys.failing.borrow_mut().push("/Commit".into());
    let r = process(&sys, &p, &iso, &work, &mut |_, _| {});
    assert!(r.is_err());
    assert!(sys.commands.borrow().iter().any(|x| x.contains("/Discard")));
    // L'immagine originale non è stata toccata.
    assert_eq!(fs::read(iso.join("sources/install.wim")).unwrap(), b"x");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn build_needs_admin_and_does_nothing_otherwise() {
    let d = tmp("adm");
    let sys = FakeSys::default();
    let r = build(&sys, &plan(&d), &mut |_, _| {});
    assert!(r.unwrap_err().contains("amministratore"));
    assert!(sys.commands.borrow().is_empty());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn full_build_sequence() {
    let d = tmp("full");
    let p = plan(&d);
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    sys.responses
        .borrow_mut()
        .push(("Mount-DiskImage".into(), "E\r\n".into()));
    let out = p.iso_out.clone();
    let work_iso = p.work.join(WORK_SUB).join("iso");
    let wi = work_iso.clone();
    sys.hooks.borrow_mut().push((
        "robocopy".into(),
        Box::new(move |_| {
            touch(&wi.join("sources/install.wim"));
            touch(&wi.join("sources/boot.wim"));
        }),
    ));
    hook_export(&sys);
    sys.hooks.borrow_mut().push((
        "oscdimg".into(),
        Box::new(move |_| {
            let _ = fs::write(&out, vec![0u8; 100_000]);
        }),
    ));
    let mut p2 = p.clone();
    p2.method = IsoMethod::Oscdimg;
    p2.delete_work = false;
    build(&sys, &p2, &mut |_, _| {}).unwrap();
    let c = sys.commands.borrow().clone();
    let pos = |s: &str| c.iter().position(|x| x.contains(s)).unwrap_or(usize::MAX);
    assert!(pos("/Cleanup-Wim") < pos("robocopy"));
    assert!(pos("robocopy") < pos("/Mount-Image"));
    assert!(pos("/Mount-Image") < pos("oscdimg"));
    let osc = c.iter().find(|x| x.contains("oscdimg")).unwrap();
    assert!(osc
        .contains("-bootdata:2#p0,e,bboot\\etfsboot.com#pEF,e,befi\\microsoft\\boot\\efisys.bin"));
    assert!(osc.contains("-lout"));
    assert!(c.iter().any(|x| x.contains("Dismount-DiskImage")));
    assert!(p2.iso_out.is_file());
    let _ = fs::remove_dir_all(&d);
}

fn full_env(d: &Path, hooks_iso: bool) -> (FakeSys, Plan) {
    let p = plan(d);
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    sys.responses
        .borrow_mut()
        .push(("Mount-DiskImage".into(), "E\r\n".into()));
    let wi = p.work.join(WORK_SUB).join("iso");
    sys.hooks.borrow_mut().push((
        "robocopy".into(),
        Box::new(move |_| {
            touch(&wi.join("sources/install.wim"));
            touch(&wi.join("sources/boot.wim"));
            touch(&wi.join("boot/etfsboot.com"));
            touch(&wi.join("efi/microsoft/boot/efisys_noprompt.bin"));
        }),
    ));
    hook_export(&sys);
    if hooks_iso {
        let out = p.iso_out.clone();
        sys.hooks.borrow_mut().push((
            "IMAPI2FS".into(),
            Box::new(move |_| {
                let _ = fs::write(&out, b"iso-grande");
            }),
        ));
    }
    (sys, p)
}

#[test]
fn privilege_errors_are_translated_to_italian() {
    let msg = "Get-WindowsImage : Per eseguire l'operazione richiesta è necessaria \
l'esecuzione con privilegi elevati.";
    assert_eq!(
            friendly_privilege_error(msg.to_string()),
            "Servono i permessi di amministratore: chiudi TweakDesk e riaprilo con «Esegui come amministratore»."
        );
    assert_eq!(
            friendly_privilege_error("Access is denied. Accesso negato.".to_string()),
            "Servono i permessi di amministratore: chiudi TweakDesk e riaprilo con «Esegui come amministratore»."
        );
    assert_eq!(
        friendly_privilege_error("altro errore".to_string()),
        "altro errore"
    );
}

#[test]
fn validate_output_wim_wants_matching_extension_and_no_oscdimg() {
    let d = tmp("val_wim");
    let mut p = plan(&d);
    p.output = Output::Wim;
    // niente oscdimg.exe: con Output::Wim non deve servire.
    fs::remove_file(&p.oscdimg).unwrap();

    p.iso_out = d.join("out.iso"); // compressione Max -> vuole .wim
    assert!(validate(&p).unwrap_err().contains(".wim"));

    p.iso_out = d.join("out.esd"); // compressione Max -> vuole .wim
    assert!(validate(&p).unwrap_err().contains(".wim"));

    p.iso_out = d.join("out.wim");
    assert!(validate(&p).is_ok());

    p.compression = Compression::Esd;
    assert!(validate(&p).unwrap_err().contains(".esd"));
    p.iso_out = d.join("out.esd");
    assert!(validate(&p).is_ok());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn wim_only_skips_iso_building_and_boot_wim_and_copies_the_file() {
    let d = tmp("wim_only");
    let (sys, mut p) = full_env(&d, false);
    p.output = Output::Wim;
    p.iso_out = d.join("install.wim");
    p.delete_work = false;
    let mut log = Vec::new();
    build(&sys, &p, &mut |k, m| log.push((k, m.to_string()))).unwrap();

    let c = sys.commands.borrow().clone();
    assert!(!c.iter().any(|x| x.contains("IMAPI2FS")));
    assert!(!c.iter().any(|x| x.contains("oscdimg")));
    assert!(p.iso_out.is_file());
    assert_eq!(fs::read(&p.iso_out).unwrap(), b"nuovo");
    assert!(log
        .iter()
        .any(|(k, m)| *k == Kind::Ok && m.contains("install.wim pronto")));

    // boot.wim, file da togliere e autounattend.xml riguardano solo l'ISO: niente lavoro in più.
    let iso_dir = p.work.join(WORK_SUB).join("iso");
    assert!(!iso_dir.join("autounattend.xml").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn wim_only_with_esd_compression_produces_install_esd() {
    let d = tmp("wim_only_esd");
    let (sys, mut p) = full_env(&d, false);
    p.output = Output::Wim;
    p.compression = Compression::Esd;
    p.iso_out = d.join("install.esd");
    p.delete_work = false;
    build(&sys, &p, &mut |_, _| {}).unwrap();
    assert!(p.iso_out.is_file());
    assert_eq!(fs::read(&p.iso_out).unwrap(), b"nuovo");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn write_panther_unattend_creates_the_folder_and_the_file() {
    let d = tmp("panther");
    let mnt = d.join("mnt_1");
    fs::create_dir_all(&mnt).unwrap();
    write_panther_unattend(&mnt, &unattend::Options::default()).unwrap();
    let f = mnt.join("Windows").join("Panther").join("unattend.xml");
    assert!(f.is_file());
    let xml = fs::read_to_string(&f).unwrap();
    assert!(xml.contains("HideOnlineAccountScreens"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn process_install_skips_panther_unattend_when_none() {
    let d = tmp("no_unattend");
    let (sys, mut p) = full_env(&d, false);
    p.output = Output::Wim;
    p.iso_out = d.join("install.wim");
    p.unattend = None;
    p.delete_work = false;
    build(&sys, &p, &mut |_, _| {}).unwrap();
    assert!(!p
        .work
        .join(WORK_SUB)
        .join("mnt_6")
        .join("Windows")
        .join("Panther")
        .join("unattend.xml")
        .exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn process_install_writes_panther_unattend_for_wim_only_output() {
    // Senza una ISO avviabile non c'è un autounattend.xml sui supporti: l'account
    // locale deve comunque funzionare, scritto dentro l'immagine stessa.
    let d = tmp("wim_unattend");
    let (sys, mut p) = full_env(&d, false);
    p.output = Output::Wim;
    p.iso_out = d.join("install.wim");
    p.delete_work = false;
    let mut log = Vec::new();
    build(&sys, &p, &mut |k, m| log.push((k, m.to_string()))).unwrap();
    let f = p
        .work
        .join(WORK_SUB)
        .join("mnt_6")
        .join("Windows")
        .join("Panther")
        .join("unattend.xml");
    assert!(f.is_file());
    assert!(fs::read_to_string(&f)
        .unwrap()
        .contains("HideOnlineAccountScreens"));
    assert!(log
        .iter()
        .any(|(k, m)| *k == Kind::Ok && m.contains("Panther")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn imapi_script_has_udf_and_both_boot_images() {
    let s = imapi_script(
        Path::new("C:\\w\\iso"),
        Path::new("C:\\o.iso"),
        "WIN11",
        Path::new("C:\\w\\iso\\boot\\etfsboot.com"),
        Path::new("C:\\w\\iso\\efi\\microsoft\\boot\\efisys_noprompt.bin"),
    );
    assert!(s.contains("IMAPI2FS.MsftFileSystemImage"));
    assert!(s.contains("FileSystemsToCreate = 4"));
    assert!(s.contains("UDFRevision = 258"));
    assert!(s.contains("etfsboot.com' 0") && s.contains("efisys_noprompt.bin' 239"));
    assert!(s.contains("AddTree('C:\\w\\iso', $false)"));
    assert!(s.contains("[TdIso]::Create('C:\\o.iso'"));
    assert!(!s.contains("unsafe"));
}

#[test]
fn imapi_build_is_the_default_path() {
    let d = tmp("imapi");
    let (sys, mut p) = full_env(&d, true);
    p.delete_work = false;
    build(&sys, &p, &mut |_, _| {}).unwrap();
    let c = sys.commands.borrow().clone();
    assert!(c.iter().any(|x| x.contains("IMAPI2FS.MsftFileSystemImage")));
    assert!(!c.iter().any(|x| x.contains("oscdimg")));
    assert!(p.iso_out.is_file());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn imapi_failure_falls_back_to_oscdimg() {
    let d = tmp("fallback");
    let (sys, mut p) = full_env(&d, false);
    p.delete_work = false;
    sys.failing.borrow_mut().push("IMAPI2FS".into());
    let out = p.iso_out.clone();
    sys.hooks.borrow_mut().push((
        "oscdimg".into(),
        Box::new(move |_| {
            let _ = fs::write(&out, b"iso-grande");
        }),
    ));
    let mut log = Vec::new();
    build(&sys, &p, &mut |k, m| log.push((k, m.to_string()))).unwrap();
    assert!(log
        .iter()
        .any(|(k, m)| *k == Kind::Warn && m.contains("provo con oscdimg")));
    assert!(sys.commands.borrow().iter().any(|x| x.contains("oscdimg")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn imapi_failure_without_oscdimg_is_an_error() {
    let d = tmp("nofallback");
    let (sys, mut p) = full_env(&d, false);
    p.delete_work = false;
    let _ = fs::remove_file(&p.oscdimg);
    sys.failing.borrow_mut().push("IMAPI2FS".into());
    assert!(build(&sys, &p, &mut |_, _| {}).is_err());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn truncated_iso_is_rejected_and_removed() {
    let d = tmp("small");
    let (sys, mut p) = full_env(&d, false);
    p.delete_work = false;
    // install.wim finto più grande della ISO prodotta.
    let out = p.iso_out.clone();
    let wi = p
        .work
        .join(WORK_SUB)
        .join("iso")
        .join("sources")
        .join("install.wim");
    sys.hooks.borrow_mut().push((
        "IMAPI2FS".into(),
        Box::new(move |_| {
            let _ = fs::write(&wi, vec![0u8; 5000]);
            let _ = fs::write(&out, b"x");
        }),
    ));
    let e = build(&sys, &p, &mut |_, _| {}).unwrap_err();
    assert!(e.contains("troppo piccola"));
    assert!(!p.iso_out.exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn updates_are_staged_with_plain_names_and_added_before_items() {
    let d = tmp("upd");
    let (sys, mut p) = full_env(&d, true);
    p.delete_work = false;
    touch(&d.join("kb1-x64.msu"));
    touch(&d.join("Aggiornamento è.msu"));
    p.updates = vec![d.join("kb1-x64.msu"), d.join("Aggiornamento è.msu")];
    build(&sys, &p, &mut |_, _| {}).unwrap();
    let upd = p.work.join(WORK_SUB).join("upd");
    assert!(upd.join("kb1-x64.msu").is_file());
    assert!(upd.join("pkg_02.msu").is_file());
    let c = sys.commands.borrow().clone();
    let a = c.iter().position(|x| x.contains("/Add-Package")).unwrap();
    assert!(c[a].contains("/PackagePath:"));
    assert!(c[a].contains("/Image:"));
    assert!(c.iter().any(|x| x.contains("/StartComponentCleanup")));
    let m = c.iter().position(|x| x.contains("/Mount-Image")).unwrap();
    assert!(m < a);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn failed_update_discards_the_image_and_stops() {
    let d = tmp("updfail");
    let (sys, mut p) = full_env(&d, true);
    p.delete_work = false;
    touch(&d.join("kb1.msu"));
    p.updates = vec![d.join("kb1.msu")];
    sys.failing.borrow_mut().push("/Add-Package".into());
    let e = build(&sys, &p, &mut |_, _| {}).unwrap_err();
    assert!(e.contains("Aggiornamenti non integrati"));
    let c = sys.commands.borrow().clone();
    assert!(c
        .iter()
        .any(|x| x.contains("/Unmount-Image") && x.contains("/Discard")));
    assert!(!p.iso_out.exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn invalid_update_files_are_rejected() {
    let d = tmp("updbad");
    let mut p = plan(&d);
    p.updates = vec![d.join("manca.msu")];
    assert!(validate(&p).is_err());
    touch(&d.join("x.exe"));
    p.updates = vec![d.join("x.exe")];
    assert!(validate(&p).unwrap_err().contains(".msu"));
    touch(&d.join("ok.CAB"));
    p.updates = vec![d.join("ok.CAB")];
    assert!(validate(&p).is_ok());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn low_disk_space_stops_before_copying() {
    let d = tmp("space");
    let (sys, p) = full_env(&d, true);
    sys.responses
        .borrow_mut()
        .push(("Get-PSDrive".into(), "10".into()));
    let e = build(&sys, &p, &mut |_, _| {}).unwrap_err();
    assert!(e.contains("Spazio insufficiente") && e.contains("minimo stimato"), "{e}");
    assert!(!sys.commands.borrow().iter().any(|x| x.contains("robocopy")));
    assert_eq!(min_work_space(6_000_000_000), 28_000_000_000);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn oscdimg_is_required_only_for_its_own_method() {
    let d = tmp("adk");
    let mut p = plan(&d);
    p.oscdimg = d.join("manca.exe");
    assert!(validate(&p).is_ok());
    p.method = IsoMethod::Oscdimg;
    assert!(validate(&p).unwrap_err().contains("oscdimg"));
}

#[test]
fn a_failed_export_keeps_the_original_install_image() {
    let d = tmp("keep_wim");
    let mut p = plan(&d);
    p.compression = Compression::Esd;
    p.unattend = None;
    let iso = d.join("iso");
    touch(&iso.join("sources/install.wim"));
    let work = d.join("w");
    fs::create_dir_all(&work).unwrap();
    // Nessun hook: DISM «riesce» ma il file nuovo non c'è.
    let sys = FakeSys {
        admin: true,
        ..FakeSys::default()
    };
    p.boot_clean = false;
    p.boot_bypass = false;
    p.boot_setup_only = false;
    assert!(process(&sys, &p, &iso, &work, &mut |_, _| {}).is_err());
    assert!(iso.join("sources/install.wim").is_file());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn boot_bypass_stops_when_the_registry_cannot_be_written_or_unloaded() {
    for broken in ["BypassRAMCheck", "reg unload HKLM\\zTD_BOOT"] {
        let d = tmp("boot_reg");
        let p = plan(&d);
        let iso = d.join("iso");
        touch(&iso.join("sources/boot.wim"));
        let work = d.join("w");
        fs::create_dir_all(&work).unwrap();
        let sys = FakeSys {
            admin: true,
            ..FakeSys::default()
        };
        sys.failing.borrow_mut().push(broken.into());
        let mut log = Vec::new();
        let r = process_boot(&sys, &p, &iso, &work, false, &mut |_, m| log.push(m.to_string()));
        assert!(r.is_err(), "{broken}");
        assert!(!log.iter().any(|m| m.contains("controlli di installazione disattivati")));
        let c = sys.commands.borrow();
        assert!(c.iter().any(|x| x.contains("reg unload")));
        assert!(c.iter().any(|x| x.contains("/Discard")), "{c:?}");
        let _ = fs::remove_dir_all(&d);
    }
}

#[test]
fn legacy_setup_is_written_into_boot_image() {
    let dir = std::env::temp_dir().join(format!("td_legacy_{}", std::process::id()));
    image::use_legacy_setup(&dir).unwrap();
    let ini = std::fs::read_to_string(dir.join("Windows/System32/winpeshl.ini")).unwrap();
    assert_eq!(
        ini,
        "[LaunchApps]\r\n%SYSTEMDRIVE%\\sources\\setup.exe, /legacy\r\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exported_boot_image_stays_bootable() {
    let dir = std::env::temp_dir().join(format!("td_boot_{}", std::process::id()));
    let (iso, work) = (dir.join("iso"), dir.join("work"));
    std::fs::create_dir_all(iso.join("sources")).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(iso.join("sources/boot.wim"), "x").unwrap();
    let mut p = plan(&dir);
    (p.boot_clean, p.boot_bypass, p.boot_setup_only) = (false, false, true);
    let sys = FakeSys::default();
    let new = work.join("boot_new.wim");
    sys.hooks.borrow_mut().push((
        "/Export-Image".into(),
        Box::new(move |_| std::fs::write(&new, "y").unwrap()),
    ));
    image::process_boot(&sys, &p, &iso, &work, false, &mut |_, _| {}).unwrap();
    let c = sys.commands.borrow().join("\n");
    assert!(c.contains("/SourceIndex:2") && c.contains("/Bootable"), "{c}");
    let _ = std::fs::remove_dir_all(&dir);
}
