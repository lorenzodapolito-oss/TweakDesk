# PuliziaDesk

La sezione «Pulizia e avvio» di TweakDesk come programma a sé (Windows 10 e 11).

- **Pulizia**: «1 Analizza» mostra quanto spazio si libera, «2 Pulisci» elimina. File temporanei, cestino, miniature, rapporti di errore, registri, download di Windows Update, cache DNS e shader, cache dei browser (cronologia e cookie a parte, spenti di default), cache di applicazioni comuni e, fra le «Avanzate», WinSxS e `Windows.old`.
- **Avvio automatico**: elenca ciò che parte con Windows (chiavi Run, cartelle Esecuzione automatica, attività pianificate all'accesso), lo disattiva/riattiva oppure lo elimina salvando prima una copia in `BackupAvvio`, accanto al programma.

I file puliti **non vanno nel cestino**. Il programma chiede i permessi di amministratore all'avvio.

Il «Backup di sistema» (install.wim) resta solo in TweakDesk.

## Compilazione

Su Windows: `cargo build --release` in questa cartella, oppure `costruisci-puliziadesk.cmd` messo in `AmbienteRust`. Il programma è `puliziadesk.exe`.
