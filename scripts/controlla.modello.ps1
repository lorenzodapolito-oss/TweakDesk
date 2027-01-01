# controlla-tweakdesk.ps1
# Verifica, sul Windows installato, che le rimozioni e le ottimizzazioni di TweakDesk ci siano davvero.
# Legge soltanto: non cambia niente. L'elenco delle voci viene dal catalogo di TweakDesk
# (file generato: non modificarlo a mano).
#
# USO (PowerShell come amministratore):
#   powershell -ExecutionPolicy Bypass -File .\controlla-tweakdesk.ps1
#   ... -Livello Sicuro | Standard | Estremo (predefinito) | Tutto (anche le voci Extra)
# Il resoconto viene salvato sul Desktop in controllo-tweakdesk.txt.
param(
    [ValidateSet('Sicuro', 'Standard', 'Estremo', 'Tutto')]
    [string]$Livello = 'Estremo',
    [string]$Resoconto = '',
    # elenco di voci separate da virgola (lo usa il tasto «Verifica debloat»): vince su -Livello
    [string]$Solo = ''
)
$ErrorActionPreference = 'Stop'

# ---- catalogo ----
@@CATALOGO@@
# ---- fine catalogo ----

$righe = New-Object System.Collections.Generic.List[string]
function Scrivi([string]$testo, [string]$colore = 'Gray') {
    Write-Host $testo -ForegroundColor $colore
    $righe.Add($testo)
}

# Ogni elenco si legge una volta sola; se la lettura fallisce le voci risultano «NON VERIFICABILI», mai a posto.
$letture = @{}
function Leggi([string]$nome, [scriptblock]$come) {
    if (-not $letture.ContainsKey($nome)) {
        try { $letture[$nome] = @{ dati = @(& $come) } } catch { $letture[$nome] = @{ errore = $_.Exception.Message } }
    }
    if ($letture[$nome].errore) { throw $letture[$nome].errore }
    $letture[$nome].dati
}

function Chiave([string]$chiave) {
    $piena = $chiave -replace '^HKLM\\', 'HKEY_LOCAL_MACHINE\' -replace '^HKCU\\', 'HKEY_CURRENT_USER\'
    try { Get-Item -LiteralPath ('Registry::' + $piena) } catch [System.Management.Automation.ItemNotFoundException] { $null }
}

# Restituisce @{ esito = 'si' | 'no' | 'nota'; testo = '...' }
function Controlla($a) {
    switch ($a.t) {
        'appx' {
            $tutte = @(Leggi 'appx' { Get-AppxPackage -AllUsers } | Where-Object { $_.Name -like ($a.n + '*') } | ForEach-Object { $_.Name })
            $nuovi = @(Leggi 'provisioned' { Get-AppxProvisionedPackage -Online } | Where-Object { $_.DisplayName -like ($a.n + '*') } | ForEach-Object { $_.DisplayName })
            if ($tutte.Count -eq 0 -and $nuovi.Count -eq 0) { return @{ esito = 'si'; testo = "app $($a.n): assente" } }
            $dove = @()
            if ($tutte.Count) { $dove += 'installata (' + (($tutte | Sort-Object -Unique) -join ', ') + ')' }
            if ($nuovi.Count) { $dove += 'preinstallata per i nuovi utenti' }
            return @{ esito = 'no'; testo = "app $($a.n): ANCORA " + ($dove -join ', ') }
        }
        'reg' {
            $k = Chiave $a.k
            $v = if ($k) { $k.GetValue($a.n, $null) } else { $null }
            $nome = if ($a.n) { $a.n } else { '(predefinito)' }
            if ($null -ne $v -and [string]$v -eq $a.d) { return @{ esito = 'si'; testo = "registro $nome = $v" } }
            $ora = if ($null -eq $v) { 'manca' } else { "vale $v" }
            return @{ esito = 'no'; testo = "registro $($a.k)\$nome $ora (atteso '$($a.d)')" }
        }
        'regdel' {
            $k = Chiave $a.k
            if ($k -and $null -ne $k.GetValue($a.n, $null)) { return @{ esito = 'no'; testo = "registro $($a.k)\$($a.n): c'è ancora" } }
            return @{ esito = 'si'; testo = "registro $($a.n): tolto" }
        }
        'svc' {
            $k = Chiave ('HKLM\SYSTEM\CurrentControlSet\Services\' + $a.n)
            if (-not $k) { return @{ esito = 'si'; testo = "servizio $($a.n): non presente" } }
            $start = $k.GetValue('Start', $null)
            $in = @(Leggi 'servizi' { Get-Service } | Where-Object { $_.Name -eq $a.n -and $_.Status -eq 'Running' }).Count
            $stato = if ($in) { ', IN ESECUZIONE (riavvia e ricontrolla)' } else { '' }
            if ($start -eq $a.d) { return @{ esito = 'si'; testo = "servizio $($a.n): avvio $start$stato" } }
            return @{ esito = 'no'; testo = "servizio $($a.n): avvio $start (atteso $($a.d))$stato" }
        }
        'task' {
            $attive = @(Leggi 'attivita' { Get-ScheduledTask } | Where-Object { ($_.TaskPath + $_.TaskName) -like $a.n -and [string]$_.State -ne 'Disabled' } | ForEach-Object { $_.TaskName })
            if ($attive.Count -eq 0) { return @{ esito = 'si'; testo = "attività $($a.n): assente o disattivata" } }
            return @{ esito = 'no'; testo = "attività ANCORA attive in $($a.n): $($attive -join ', ')" }
        }
        'feature' {
            $f = @(Leggi 'funzionalita' { Get-WindowsOptionalFeature -Online } | Where-Object { $_.FeatureName -eq $a.n })
            if ($f.Count -eq 0 -or [string]$f[0].State -like 'Disabled*') { return @{ esito = 'si'; testo = "funzionalità $($a.n): spenta o assente" } }
            return @{ esito = 'no'; testo = "funzionalità $($a.n): $($f[0].State)" }
        }
        'capability' {
            $c = @(Leggi 'capacita' { Get-WindowsCapability -Online } | Where-Object { $_.Name -like ($a.n + '*') -and [string]$_.State -eq 'Installed' })
            if ($c.Count -eq 0) { return @{ esito = 'si'; testo = "componente $($a.n): assente" } }
            return @{ esito = 'no'; testo = "componente $($a.n): ANCORA installato" }
        }
        'delete' {
            $p = Join-Path $env:SystemRoot $a.n
            # temporanei, log e cache si riformano con l'uso: si segnalano, non contano come mancati
            if (Test-Path -Path $p) { return @{ esito = 'nota'; testo = "$p esiste (può essersi riformato dopo l'installazione)" } }
            return @{ esito = 'si'; testo = "$p non c'è" }
        }
        'powerplan' {
            $o = (& powercfg /getactivescheme) -join ' '
            if ($o -match '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c') { return @{ esito = 'si'; testo = 'piano Prestazioni elevate attivo' } }
            return @{ esito = 'no'; testo = "piano attivo: $o" }
        }
        default { return @{ esito = 'nota'; testo = "$($a.n): non si può verificare da qui" } }
    }
}

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { Write-Host 'Apri PowerShell COME AMMINISTRATORE e rilancia: senza, i controlli non sono attendibili.' -ForegroundColor Red; exit 1 }

$ordine = @{ Sicuro = 1; Standard = 2; Estremo = 3; Extra = 4 }
$fino = if ($Livello -eq 'Tutto') { 4 } else { $ordine[$Livello] }
$conta = @{ 'APPLICATA' = 0; 'PARZIALE' = 0; 'NON APPLICATA' = 0; 'NON VERIFICABILE' = 0 }
$gruppo = ''

$scelte = @($Solo -split ',' | Where-Object { $_ })
$cosa = if ($scelte.Count) { "$($scelte.Count) voci scelte" } else { "livello $Livello" }
Scrivi "Controllo TweakDesk, $cosa - $(Get-Date -Format 'dd/MM/yyyy HH:mm') - $([Environment]::OSVersion.Version)"
if (-not $scelte.Count) { Scrivi 'Le voci che non avevi selezionato in TweakDesk risultano non applicate: è normale.' }

foreach ($voce in $Voci) {
    if ($scelte.Count) { if ($scelte -notcontains $voce.id) { continue } }
    elseif ($ordine[$voce.livello] -gt $fino) { continue }
    if ($voce.gruppo -ne $gruppo) { $gruppo = $voce.gruppo; Scrivi ''; Scrivi "== $gruppo ==" 'Cyan' }
    $esiti = @(foreach ($a in $voce.azioni) {
        try { Controlla $a } catch { @{ esito = 'errore'; testo = "$($a.n): lettura non riuscita ($($_.Exception.Message))" } }
    })
    $si = @($esiti | Where-Object { $_.esito -eq 'si' }).Count
    $no = @($esiti | Where-Object { $_.esito -eq 'no' }).Count
    $errori = @($esiti | Where-Object { $_.esito -eq 'errore' }).Count
    # una voce di sole app è mancata anche se ne resta una sola (le altre possono non esserci mai state)
    $soloApp = @($voce.azioni | Where-Object { $_.t -ne 'appx' }).Count -eq 0
    $stato = if ($no -and $si -and -not $soloApp) { 'PARZIALE' } elseif ($no) { 'NON APPLICATA' } elseif ($errori -or -not $si) { 'NON VERIFICABILE' } else { 'APPLICATA' }
    $conta[$stato]++
    $colore = @{ 'APPLICATA' = 'Green'; 'PARZIALE' = 'Yellow'; 'NON APPLICATA' = 'Red'; 'NON VERIFICABILE' = 'DarkYellow' }[$stato]
    Scrivi ('[{0}] {1}' -f $stato, $voce.nome) $colore
    if ($stato -ne 'APPLICATA') {
        foreach ($e in $esiti) { if ($e.esito -ne 'si') { Scrivi "      - $($e.testo)" } }
    }
}

Scrivi ''
Scrivi ('TOTALE: {0} applicate, {1} parziali, {2} non applicate, {3} non verificabili' -f $conta['APPLICATA'], $conta['PARZIALE'], $conta['NON APPLICATA'], $conta['NON VERIFICABILE']) 'Cyan'

Scrivi ''
Scrivi '== App presenti (tutti gli utenti) ==' 'Cyan'
try { Leggi 'appx' { Get-AppxPackage -AllUsers } | ForEach-Object { $_.Name } | Sort-Object -Unique | ForEach-Object { Scrivi "  $_" } }
catch { Scrivi "  lettura non riuscita: $($_.Exception.Message)" 'Red' }

if (-not $Resoconto) { $Resoconto = Join-Path ([Environment]::GetFolderPath('Desktop')) 'controllo-tweakdesk.txt' }
$righe | Set-Content -LiteralPath $Resoconto -Encoding UTF8
Write-Host ''
Write-Host "Resoconto salvato in $Resoconto" -ForegroundColor Green
