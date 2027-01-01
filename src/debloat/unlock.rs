//! Chiavi protette delle immagini montate. In TaskCache e in alcuni servizi l'amministratore
//! può solo leggere: `reg` risponde «Accesso negato». Qui ci si prende la proprietà della
//! chiave (privilegio di chi amministra) e si riprova. Vale solo per i rami caricati di
//! un'immagine, mai per il sistema in uso.

use crate::clean::sys::Sys;
use crate::debloat::ps;
use crate::debloat::target::ps_quote;

/// Attiva i privilegi (prendere proprietà, backup, ripristino) e prepara le funzioni.
/// Solo apici singoli: le virgolette si perderebbero passando lo script a PowerShell.
const PRELUDE: &str = r"$ErrorActionPreference = 'Stop'
$q = [char]34
$sig = '[DllImport(' + $q + 'ntdll.dll' + $q + ')] public static extern int RtlAdjustPrivilege(int p, bool e, bool t, out bool w);'
$nt = Add-Type -MemberDefinition $sig -Name Priv -Namespace TweakDesk -PassThru
$was = $false
foreach ($p in 9, 17, 18) { [void]$nt::RtlAdjustPrivilege($p, $true, $false, [ref]$was) }
$admins = New-Object Security.Principal.SecurityIdentifier 'S-1-5-32-544'
function Open-Key($path, $rights) {
  [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($path, [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree, [Security.AccessControl.RegistryRights]$rights)
}
function Grant-Admins($path) {
  $k = Open-Key $path 'TakeOwnership'
  $a = New-Object Security.AccessControl.RegistrySecurity
  $a.SetOwner($admins)
  $k.SetAccessControl($a)
  $k.Close()
  $k = Open-Key $path 'ReadPermissions, ChangePermissions'
  $a = $k.GetAccessControl()
  $a.AddAccessRule((New-Object Security.AccessControl.RegistryAccessRule($admins, 'FullControl', 'ContainerInherit', 'None', 'Allow')))
  $k.SetAccessControl($a)
  $k.Close()
}
function Grant-Tree($path) {
  Grant-Admins $path
  $k = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($path)
  $names = $k.GetSubKeyNames()
  $k.Close()
  foreach ($n in $names) { Grant-Tree ($path + '\' + $n) }
}
";

fn subkey(key: &str) -> Result<&str, String> {
    key.strip_prefix("HKLM\\zTD_")
        .map(|_| &key["HKLM\\".len()..])
        .ok_or_else(|| format!("chiave non di un'immagine: {key}"))
}

/// Scrive un valore DWORD in una chiave protetta, poi le restituisce proprietario e permessi.
pub fn set_dword(sys: &dyn Sys, key: &str, name: &str, data: u32) -> Result<(), String> {
    let script = format!(
        "{PRELUDE}$path = {path}
$k = Open-Key $path 'ReadPermissions'
$sddl = $k.GetAccessControl('Owner, Access').GetSecurityDescriptorSddlForm('Owner, Access')
$k.Close()
Grant-Admins $path
try {{
  $k = Open-Key $path 'SetValue'
  $k.SetValue({name}, {data}, [Microsoft.Win32.RegistryValueKind]::DWord)
  $k.Close()
}} finally {{
  $old = New-Object Security.AccessControl.RegistrySecurity
  $old.SetSecurityDescriptorSddlForm($sddl)
  $k = Open-Key $path 'TakeOwnership, ChangePermissions'
  $k.SetAccessControl($old)
  $k.Close()
}}",
        path = ps_quote(subkey(key)?),
        name = ps_quote(name),
    );
    ps::run(sys, &script).map(|_| ())
}

/// Cancella una chiave con tutto il contenuto; se è protetta se ne prende prima la proprietà.
pub fn delete_key(sys: &dyn Sys, key: &str) -> Result<(), String> {
    let Err(first) = sys.run("reg", &["delete", key, "/f"]) else {
        return Ok(());
    };
    if sys.run("reg", &["query", key]).is_err() {
        return Err(first); // la chiave non c'è: niente da sbloccare
    }
    let script = format!("{PRELUDE}Grant-Tree {}", ps_quote(subkey(key)?));
    ps::run(sys, &script).map_err(|e| format!("{first} ({e})"))?;
    sys.run("reg", &["delete", key, "/f"]).map(|_| ())
}
