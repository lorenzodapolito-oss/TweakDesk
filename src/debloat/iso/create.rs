//! Creazione della ISO avviabile (IMAPI con PowerShell, ripiego su oscdimg del Windows ADK) e
//! installazione degli strumenti ADK.

use super::*;
use crate::clean::engine::Env;
use crate::clean::sys::Sys;
use crate::debloat::apply::Kind;
use crate::debloat::ps::run as ps;
use crate::debloat::target::{join_rel, ps_quote};
use std::fs;
use std::path::{Path, PathBuf};

/// Cerca `oscdimg.exe` (fa parte del Windows ADK).
pub fn find_oscdimg(env: &dyn Env) -> Option<PathBuf> {
    let rel = "Windows Kits\\10\\Assessment and Deployment Kit\\Deployment Tools\\amd64\\Oscdimg\\oscdimg.exe";
    ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(|v| env.var(v))
        .map(|base| join_rel(Path::new(&base), rel))
        .find(|p| p.is_file())
}

/// Programma di installazione del Windows ADK (scaricato direttamente da Microsoft).
pub const ADK_URL: &str =
    "https://download.microsoft.com/download/6/7/4/674ec7db-7c89-4f2b-8363-689055c2b430/adk/adksetup.exe";

/// Pagina ufficiale, se il download diretto non funziona.
pub const ADK_PAGE: &str = "https://learn.microsoft.com/windows-hardware/get-started/adk-install";

/// Scarica e installa solo i «Deployment Tools» del Windows ADK (contengono `oscdimg`).
pub fn adk_install(
    sys: &dyn Sys,
    env: &dyn Env,
    work: &Path,
    log: &mut dyn FnMut(Kind, &str),
) -> Result<PathBuf, String> {
    if let Some(p) = find_oscdimg(env) {
        log(Kind::Ok, "oscdimg.exe è già presente");
        return Ok(p);
    }
    if !sys.is_admin() {
        return Err(
            "Servono i permessi di amministratore (riavvia TweakDesk come amministratore)".into(),
        );
    }
    fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
    let setup = work.join("adksetup.exe");
    let _ = fs::remove_file(&setup);
    log(
        Kind::Info,
        "Scarico il programma di installazione del Windows ADK da Microsoft…",
    );
    let dl = format!(
        "$ProgressPreference = 'SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         Invoke-WebRequest -UseBasicParsing -Uri {} -OutFile {}",
        ps_quote(ADK_URL),
        ps_quote(&setup.to_string_lossy())
    );
    ps(sys, &dl)
        .map_err(|e| format!("Download non riuscito: {e}. Puoi scaricarlo a mano da {ADK_PAGE}"))?;
    let size = fs::metadata(&setup).map(|m| m.len()).unwrap_or(0);
    if size < 1_000_000 {
        let _ = fs::remove_file(&setup);
        return Err(format!(
            "Il file scaricato non è valido. Scaricalo a mano da {ADK_PAGE}"
        ));
    }
    log(
        Kind::Info,
        "Installo i Deployment Tools (qualche minuto, serve internet)…",
    );
    let run = format!(
        "$p = Start-Process -FilePath {} -ArgumentList '/quiet','/norestart','/ceip','off','/features','OptionId.DeploymentTools' -Wait -PassThru; \
         if ($p.ExitCode -ne 0 -and $p.ExitCode -ne 3010) {{ exit $p.ExitCode }}",
        ps_quote(&setup.to_string_lossy())
    );
    let r = ps(sys, &run);
    let _ = fs::remove_file(&setup);
    r.map_err(|e| format!("Installazione non riuscita: {e}"))?;
    let found = find_oscdimg(env)
        .ok_or("Installato, ma oscdimg.exe non è stato trovato: indica il file a mano")?;
    log(
        Kind::Ok,
        &format!("oscdimg.exe pronto: {}", found.display()),
    );
    Ok(found)
}

/// Codice C# che scrive il risultato di IMAPI su file (senza `unsafe`).
const IMAPI_CS: &str = "using System; using System.IO; using System.Runtime.InteropServices; using System.Runtime.InteropServices.ComTypes;\n\
public static class TdIso {\n\
  public static void Create(string path, object stream, int blockSize, int totalBlocks) {\n\
    IStream s = (IStream)stream; byte[] buf = new byte[blockSize]; IntPtr pcb = Marshal.AllocHGlobal(4);\n\
    try { using (FileStream o = File.Create(path)) { while (totalBlocks-- > 0) { s.Read(buf, blockSize, pcb); int n = Marshal.ReadInt32(pcb); o.Write(buf, 0, n); } } }\n\
    finally { Marshal.FreeHGlobal(pcb); }\n\
  }\n\
}";

/// Script PowerShell che crea la ISO (UDF 1.02, avvio BIOS ed EFI) con IMAPI.
pub fn imapi_script(iso: &Path, out: &Path, label: &str, bios: &Path, efi: &Path) -> String {
    format!(
        "$ErrorActionPreference = 'Stop'\n\
Add-Type -TypeDefinition @'\n{IMAPI_CS}\n'@\n\
function New-Boot($file, $platform) {{\n\
  $st = New-Object -ComObject ADODB.Stream; $st.Open(); $st.Type = 1; $st.LoadFromFile($file)\n\
  $b = New-Object -ComObject IMAPI2FS.BootOptions; $b.PlatformId = $platform; $b.Emulation = 0; $b.AssignBootImage($st); $b\n\
}}\n\
$fsi = New-Object -ComObject IMAPI2FS.MsftFileSystemImage\n\
$fsi.FileSystemsToCreate = 4\n\
$fsi.UDFRevision = 258\n\
$fsi.FreeMediaBlocks = 0\n\
$fsi.VolumeName = {label}\n\
$fsi.BootImageOptionsArray = @((New-Boot {bios} 0), (New-Boot {efi} 239))\n\
$fsi.Root.AddTree({iso}, $false)\n\
$r = $fsi.CreateResultImage()\n\
[TdIso]::Create({out}, $r.ImageStream, $r.BlockSize, $r.TotalBlocks)\n",
        label = ps_quote(label),
        bios = ps_quote(&bios.to_string_lossy()),
        efi = ps_quote(&efi.to_string_lossy()),
        iso = ps_quote(&iso.to_string_lossy()),
        out = ps_quote(&out.to_string_lossy()),
    )
}

pub(super) fn iso_label(plan: &Plan) -> String {
    drive_label(
        &plan
            .iso_out
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
    )
}

pub(super) fn efi_file(iso: &Path) -> PathBuf {
    let dir = join_rel(iso, "efi\\microsoft\\boot");
    let nop = dir.join("efisys_noprompt.bin");
    if nop.is_file() {
        nop
    } else {
        dir.join("efisys.bin")
    }
}

pub(super) fn build_with_imapi(sys: &dyn Sys, plan: &Plan, iso: &Path) -> Result<(), String> {
    let bios = join_rel(iso, "boot\\etfsboot.com");
    let efi = efi_file(iso);
    for f in [&bios, &efi] {
        if !f.is_file() {
            return Err(format!("File di avvio mancante nella ISO: {}", f.display()));
        }
    }
    let script = imapi_script(iso, &plan.iso_out, &iso_label(plan), &bios, &efi);
    ps(sys, &script).map(|_| ())
}

pub(super) fn build_with_oscdimg(sys: &dyn Sys, plan: &Plan, iso: &Path) -> Result<(), String> {
    let efi_rel = if efi_file(iso).ends_with("efisys_noprompt.bin") {
        "efi\\microsoft\\boot\\efisys_noprompt.bin"
    } else {
        "efi\\microsoft\\boot\\efisys.bin"
    };
    let boot = format!("-bootdata:2#p0,e,bboot\\etfsboot.com#pEF,e,b{efi_rel}");
    let script = format!(
        "Set-Location -LiteralPath {}; & {} -m -o -u2 -udfver102 {} {} . {}; if ($LASTEXITCODE -ne 0) {{ exit 1 }}",
        ps_quote(&iso.to_string_lossy()),
        ps_quote(&plan.oscdimg.to_string_lossy()),
        ps_quote(&format!("-l{}", iso_label(plan))),
        ps_quote(&boot),
        ps_quote(&plan.iso_out.to_string_lossy()),
    );
    ps(sys, &script).map(|_| ())
}

pub(super) fn largest_file_in(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len())
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

/// Crea il file .iso con il metodo scelto; se IMAPI non riesce, prova oscdimg quando c'è.
pub(super) fn build_iso_file(
    sys: &dyn Sys,
    plan: &Plan,
    iso: &Path,
    log: &mut dyn FnMut(Kind, &str),
) -> Result<(), String> {
    let first = match plan.method {
        IsoMethod::Imapi => build_with_imapi(sys, plan, iso),
        IsoMethod::Oscdimg => build_with_oscdimg(sys, plan, iso),
    };
    let mut result = first;
    if let (Err(e), IsoMethod::Imapi) = (&result, plan.method) {
        if plan.oscdimg.is_file() {
            log(
                Kind::Warn,
                &format!("IMAPI non è riuscito ({e}): provo con oscdimg"),
            );
            let _ = fs::remove_file(&plan.iso_out);
            result = build_with_oscdimg(sys, plan, iso);
        }
    }
    result?;
    // Controllo: la ISO deve poter contenere almeno il file più grande (install.wim/esd).
    let need = largest_file_in(&iso.join("sources"));
    let got = fs::metadata(&plan.iso_out).map(|m| m.len()).unwrap_or(0);
    if got == 0 {
        return Err("La ISO non è stata creata".into());
    }
    if got < need {
        let _ = fs::remove_file(&plan.iso_out);
        return Err(format!(
            "La ISO creata è troppo piccola ({got} byte, serviva almeno {need}): file troncato, non la tengo"
        ));
    }
    Ok(())
}
