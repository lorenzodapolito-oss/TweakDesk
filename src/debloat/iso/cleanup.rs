//! Cancella la cartella di lavoro (`TweakDesk-ISO`) anche quando è rimasta un'immagine montata
//! in `mnt_*`. `dism /Cleanup-Wim` da solo non basta: scarta solo i montaggi già orfani, non le
//! immagini ancora montate. E i file di un'immagine di Windows appartengono a TrustedInstaller:
//! una normale cancellazione risponde «Accesso negato» anche all'amministratore.

use super::image::{dism, unmount};
use crate::clean::sys::Sys;
use std::fs;
use std::io;
use std::path::Path;

/// Rami di registro che TweakDesk carica da un'immagine: se restano caricati bloccano i file.
const HIVES: [&str; 4] = ["zTD_SOFTWARE", "zTD_SYSTEM", "zTD_NTUSER", "zTD_BOOT"];

/// Scarta quello che è rimasto montato in `work`, senza cancellare i file di lavoro.
pub(super) fn discard_mounts(sys: &dyn Sys, work: &Path) {
    let mounted: Vec<_> = fs::read_dir(work)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("mnt_"))
        .map(|e| e.path())
        .collect();
    if mounted.is_empty() {
        return;
    }
    for hive in HIVES {
        let _ = sys.run("reg", &["unload", &format!("HKLM\\{hive}")]);
    }
    for dir in &mounted {
        // Errore normale se la cartella non è (più) un'immagine montata.
        let _ = unmount(sys, dir, false);
    }
    let _ = dism(sys, &["/Cleanup-Wim"]);
}

/// Scarta le immagini montate e cancella `work`. L'errore dice quale file ha resistito.
pub(super) fn remove_work(sys: &dyn Sys, work: &Path) -> Result<(), String> {
    discard_mounts(sys, work);
    if !work.exists() {
        return Ok(());
    }
    force::enable_privileges();
    remove_tree(work).map_err(|(path, e)| {
        format!("{path}: {e}. Riavvia il PC e premi «Interrompi e ripulisci».")
    })
}

/// Cancella senza mai entrare in collegamenti e giunzioni: un'immagine di Windows ne contiene
/// che puntano al disco vero (per esempio a `C:\Users`), e lì non si deve toccare nulla.
fn remove_tree(path: &Path) -> Result<(), (String, io::Error)> {
    let fail = |e| (path.display().to_string(), e);
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(fail(e)),
    };
    let link = meta.file_type().is_symlink();
    if meta.is_dir() && !link {
        for entry in fs::read_dir(path).map_err(fail)? {
            remove_tree(&entry.map_err(fail)?.path())?;
        }
    }
    // Un collegamento a una cartella su Windows si toglie con `remove_dir`.
    fs::remove_file(path)
        .or_else(|_| fs::remove_dir(path))
        .or_else(|e| force::delete(path).map_err(|_| e))
        .map_err(fail)
}

/// Cancellazione con i privilegi di backup e ripristino, che passano sopra ai permessi.
#[cfg(windows)]
mod force {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct Privilege {
        count: u32,
        luid: [u32; 2],
        attributes: u32,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(process: isize, access: u32, token: *mut isize) -> i32;
        fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut [u32; 2]) -> i32;
        fn AdjustTokenPrivileges(
            token: isize,
            disable_all: i32,
            new: *const Privilege,
            len: u32,
            old: *mut c_void,
            needed: *mut u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn CloseHandle(handle: isize) -> i32;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const c_void,
            disposition: u32,
            flags: u32,
            template: isize,
        ) -> isize;
        fn SetFileInformationByHandle(file: isize, class: i32, info: *const u32, size: u32) -> i32;
    }

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain([0]).collect()
    }

    pub(super) fn enable_privileges() {
        const ADJUST_AND_QUERY: u32 = 0x28;
        let mut token = 0;
        // SAFETY: puntatori a variabili locali valide; il token viene chiuso qui.
        unsafe {
            if OpenProcessToken(GetCurrentProcess(), ADJUST_AND_QUERY, &mut token) == 0 {
                return;
            }
            for name in ["SeBackupPrivilege", "SeRestorePrivilege"] {
                let name = wide(name.as_ref());
                let mut p = Privilege {
                    count: 1,
                    luid: [0; 2],
                    attributes: 2, // SE_PRIVILEGE_ENABLED
                };
                if LookupPrivilegeValueW(null(), name.as_ptr(), &mut p.luid) != 0 {
                    AdjustTokenPrivileges(token, 0, &p, 0, null_mut(), null_mut());
                }
            }
            CloseHandle(token);
        }
    }

    pub(super) fn delete(path: &Path) -> io::Result<()> {
        const DELETE: u32 = 0x0001_0000;
        const SHARE_ALL: u32 = 7;
        const OPEN_EXISTING: u32 = 3;
        // BACKUP_SEMANTICS (usa i privilegi) + OPEN_REPARSE_POINT (il collegamento, non la meta).
        const FLAGS: u32 = 0x0200_0000 | 0x0020_0000;
        const DISPOSITION_EX: i32 = 21;
        // DELETE + POSIX_SEMANTICS + IGNORE_READONLY_ATTRIBUTE
        let how: u32 = 0x13;
        // `\\?\` toglie il limite di 260 caratteri (i percorsi di WinSxS lo superano).
        let mut long = std::ffi::OsString::from(r"\\?\");
        long.push(std::path::absolute(path)?);
        let name = wide(&long);
        // SAFETY: `name` è terminata da zero, `how` è valida; la maniglia viene chiusa qui.
        unsafe {
            let h = CreateFileW(name.as_ptr(), DELETE, SHARE_ALL, null(), OPEN_EXISTING, FLAGS, 0);
            if h == -1 {
                return Err(io::Error::last_os_error());
            }
            let ok = SetFileInformationByHandle(h, DISPOSITION_EX, &how, 4);
            let result = if ok == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            };
            CloseHandle(h);
            result
        }
    }
}

#[cfg(not(windows))]
mod force {
    pub(super) fn enable_privileges() {}
    pub(super) fn delete(_: &std::path::Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clean::sys::fake::FakeSys;
    use std::path::PathBuf;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("td_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn mounted_images_are_discarded_before_deleting() {
        let d = tmp("clean_mnt");
        let work = d.join("w");
        fs::create_dir_all(work.join("mnt_1/Windows")).ok();
        fs::write(work.join("mnt_1/Windows/x"), b"x").ok();
        let sys = FakeSys::default();
        assert_eq!(remove_work(&sys, &work), Ok(()));
        assert!(!work.exists());
        let c = sys.commands.borrow().clone();
        assert!(c
            .iter()
            .any(|x| x.contains("/Unmount-Image") && x.contains("mnt_1") && x.contains("/Discard")));
        assert!(c.iter().any(|x| x.contains("reg unload HKLM\\zTD_SOFTWARE")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn links_are_removed_without_touching_their_target() {
        let d = tmp("clean_link");
        let (work, outside) = (d.join("w"), d.join("outside"));
        fs::create_dir_all(work.join("mnt_1")).ok();
        fs::create_dir_all(&outside).ok();
        fs::write(outside.join("keep"), b"x").ok();
        let link = work.join("mnt_1/Users");
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&outside, &link);
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_dir(&outside, &link);
        if made.is_ok() {
            assert_eq!(remove_work(&FakeSys::default(), &work), Ok(()));
            assert!(!work.exists());
            assert!(outside.join("keep").is_file());
        }
        let _ = fs::remove_dir_all(&d);
    }
}
