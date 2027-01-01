# TweakDesk

Due sezioni in una sola finestra: **Impostazioni di Windows** (estrai e applica le tue impostazioni) e **Programmi, estensioni e script** (ex InstallDesk: scansione e download dei programmi installati con winget, installazione silenziosa, estensioni di Chrome, script di configurazione di Windows). Grafica a colori pastello.

Programma Windows (Rust, egui) che **estrae le tue impostazioni personali** dal registro
e le **applica su qualsiasi altro PC**, con copia di sicurezza e possibilità di annullare.

## Come si usa
1. **Estrai da questo PC**: legge circa 100 impostazioni note (Explorer, barra, privacy, reattività, criteri, energia...) e mostra solo quelle **diverse da Windows di fabbrica**.
2. **Salva profilo…**: salva le voci selezionate in un file `.tweakdesk.json` (oppure **Esporta .reg…** per un normale file di registro).
3. Sull'altro PC: **Apri profilo o .reg…** (anche un `.reg` qualsiasi: vengono lette solo voci DWORD e stringa di HKCU/HKLM), scegli le voci e premi **Applica su questo PC**.
4. **Annulla…** ripristina i valori com'erano prima (e cancella quelli che non esistevano).

## Sicurezza
- Prima di ogni applicazione i valori attuali vengono salvati in `Backup\<data>\annulla.json`, insieme a un `.reg` di ogni chiave toccata.
- Dopo la scrittura ogni voce viene riletta e verificata.
- I gruppi **Aggiornamenti Windows** e **Sicurezza ridotta** sono deselezionati di default e chiedono conferma.
- Un profilo può scrivere solo in `HKCU` e `HKLM`.
- Le voci `HKLM` richiedono i privilegi di amministratore (pulsante «Riavvia come amministratore»).
- `tweakdesk.exe` ha un manifest che chiede sempre l'amministratore (UAC) all'avvio: Windows mostra il prompt prima ancora di aprire la finestra, quindi non capita più di scoprire a metà lavoro che una voce serve l'amministratore.

## Note
- Usa `reg.exe` (indipendente dalla lingua di Windows). Compilazione: `costruisci-tweakdesk.cmd`.
- Si può passare un profilo o un `.reg` come argomento: `tweakdesk.exe profilo.tweakdesk.json`.
- Non copia file (per esempio i cursori «Elegant Dark» in `C:\Windows\Cursors`) né modifica servizi o attività pianificate.

## Programmi, estensioni e script (ex InstallDesk)

- **1 Scansiona il PC / 2 Scarica / 3 Installa**: elenca i programmi installati che winget sa scaricare, ne salva gli installer nella cartella predefinita (saltando quelli già aggiornati) e li installa in silenzio.
- **Estensioni Chrome**: estrae le estensioni di tutti i profili, salva un elenco (`.json` + pagina `.html`) e le reinstalla aprendo il Web Store a gruppi di 8 oppure con i criteri di Chrome (amministratore; `Rimuovi-installazione-forzata.reg` li annulla).
- **Configurazione Windows**: script incorporati (MegaConfig, Italiano + orario, Ottimizza, Attivazione, Blocca Windows Update, sposta cartelle su D:, esporta/importa menu Start e taskbar, Gallery, menu contestuale classico o di Windows 11). Quelli ad alto impatto chiedono conferma.

## Pulizia e avvio (alla CCleaner)

Terza sezione, **Pulizia e avvio**:

- **Pulizia**: «1 Analizza» mostra quanto spazio si libera, «2 Pulisci» elimina. Voci: file temporanei (utente e Windows), cestino, miniature, rapporti di errore, dump di memoria, registri, download di Windows Update, cache DNS e shader, cache di Chrome, Edge, Brave, Firefox (cookie e cronologia a parte, spenti di default), Discord, Spotify, Teams, Office, VS Code, Steam, NVIDIA. Nel gruppo **Avanzate**: componenti superati di WinSxS e `Windows.old` (spenti di default, con avviso).
- **Avvio automatico**: elenca i programmi che partono con Windows (chiavi Run, cartelle Esecuzione automatica, attività pianificate all'accesso). La casella li **disattiva/riattiva** come il Task Manager (reversibile); «Elimina» li rimuove salvando prima una copia in `BackupAvvio`.
- **Backup di sistema (install.wim)**: crea una copia ombra (VSS) del disco e la salva con `dism /Capture-Image` in un file `.wim` (come Dism++). Non sovrascrive file esistenti; esclude pagefile, hiberfil e il file stesso.

Sicurezza: ogni percorso viene espanso da variabili d'ambiente (se mancano, la voce è saltata), `..` e radici dei dischi sono rifiutati, i collegamenti simbolici non vengono seguiti, e i file in uso vengono saltati senza errori. Le voci che richiedono l'amministratore sono segnate e saltate se non lo sei.

## Debloat e ottimizzazione

Scheda **Debloat e ottimizzazione**, con due sottoschede:

- **Windows installato**: applica le voci scelte al sistema in uso. «Annulla» ripristina registro e servizi; app, funzionalità e file tolti non si recuperano. Non crea punti di ripristino.
- **ISO di Windows 11**: copia la ISO, applica le voci a ogni edizione scelta, pulisce `boot.wim`, sceglie la compressione (WIM o ESD), aggiunge `autounattend.xml` (account locale, lingua, salto dei controlli TPM/RAM, schermate iniziali, Compact OS) e ricrea la ISO avviabile (BIOS + UEFI) con lo strumento già presente in Windows (IMAPI), senza scaricare nulla. Se IMAPI non riesce, ripiega su `oscdimg` del Windows ADK (c’è il pulsante per scaricarlo e installarlo). In alternativa si può creare solo il file `install.wim`/`install.esd`, senza passare da una ISO completa. In entrambi i casi, di default salta la richiesta di account Microsoft/connessione di rete all'avvio: va subito alla creazione dell'account locale (si scrive nel registro dell'immagine, quindi vale anche creando solo l'install.wim). Non integra driver.

Tre livelli con pulsante rapido: **Sicuro**, **Standard** (include il Sicuro) ed **Estremo** (include Sicuro e Standard, più Edge, Hyper-V/Sandbox/WSL, SMB1/Telnet/TFTP/Work Folders/XPS, Fax, Defender, SmartScreen, Windows Update e l'Ambiente di ripristino WinRE: ogni voce rischiosa ha il suo avviso). Un quarto gruppo, **Extra**, raccoglie voci che nessun pulsante rapido seleziona mai (Store, winget, Calcolatrice, Foto, Fotocamera, Strumento di cattura, Paint, Blocco note, Terminale, interfaccia di Sicurezza di Windows, servizi Store, riconoscimento vocale/scrittura a mano/OCR, Windows Hello): si scelgono solo spuntandole una per una. .NET Framework non è mai rimovibile.

**Verifica debloat** (dalla 2.9.0, scheda «ISO Lite di Windows») controlla sul Windows installato le voci spuntate e apre il resoconto; non modifica niente. Lo stesso controllo, da PowerShell: `scripts\controlla-tweakdesk.ps1`.

**Silenzioso** (dalla 2.8.0) è un quarto pulsante: seleziona solo ciò che riduce i processi in background (telemetria, Xbox, segnalazione errori, SysMain, Windows Search, diagnostica, attività di manutenzione, Ottimizzazione recapito, app in background) senza toccare Windows Update, Defender, Store o stampa. Alcune voci, come l'indicizzazione di Search, sono anche nel livello Standard. Limiti: Windows può riattivare da solo certi servizi e, se Edge resta, ricreare quelli del suo aggiornamento; con la 2.8.0, sulle ISO le attività pianificate vengono tolte anche dal registro (TaskCache). Dalla 2.8.1, se nell'immagine una chiave protetta risponde «Accesso negato» (attività, alcuni servizi), TweakDesk se ne prende la proprietà e riprova.

Servono i permessi di amministratore. Provare sempre prima in una macchina virtuale.

- **Cartella di lavoro sicura**: se il percorso scelto ha spazi, accenti o è troppo lungo, TweakDesk usa `X:\TDwork` sullo stesso disco e controlla lo spazio libero.
- **Aggiornamenti nella ISO**: puoi aggiungere file `.msu`/`.cab` (dal Catalogo di Microsoft Update); vengono integrati in ogni edizione con DISM prima delle voci scelte.
- **ISO da UUP dump**: indichi lo zip scaricato da uupdump.net, TweakDesk lo estrae in una cartella corta ed esegue lo script; la ISO prodotta diventa quella di partenza.
- **Download di Windows senza errori di rete**: prima di avviare lo script di UUP dump, TweakDesk pulisce dal file hosts le righe che bloccano i server Microsoft (con copia `hosts.tweakdesk.bak`), controlla che il DNS risolva `tlu.dl.delivery.mp.microsoft.com` e limita a 6 i tentativi dello script (di suo ripete all'infinito). Pulsanti «Controlla la rete», «Imposta DNS pubblici» (1.1.1.1 / 8.8.8.8) e «DNS automatici».
- **Registro su file**: sia «Applica» sul sistema in uso sia la creazione di ISO/install.wim salvano un resoconto leggibile su disco (`TweakDesk\BackupDebloat\log-AAAAMMGG-HHMMSS.txt` oppure `<file creato>.log.txt`), così resta una lista precisa di cosa è stato applicato/rimosso anche dopo aver chiuso il programma o installato l'immagine su un altro PC.
- L'uscita della scheda «ISO di Windows 11» è preimpostata su **«Solo install.wim»**: chi vuole la ISO avviabile la seleziona a mano.

## Verificare cosa è stato tolto dopo l'installazione

`scripts/controlla-tweakdesk.ps1` controlla, su una copia di Windows già installata, lo stato delle voci del livello Estremo (Defender, SmartScreen, Edge, Hyper-V/Sandbox, WSL, SMB1/Telnet/TFTP/Work Folders/XPS, Fax, file di Windows Update, WinSxS) e stampa l'elenco di app e servizi ancora presenti. Si lancia con un comando unico da PowerShell aperto come amministratore:

```
powershell -ExecutionPolicy Bypass -File .\controlla-tweakdesk.ps1
```

Per salvare l'esito su file: aggiungere `| Tee-Object controllo-tweakdesk.txt` allo stesso comando.

## Scheda «Programmi» (2.3)

La scheda ora è LiberDesk: gestisce le app **portabili** di una cartella `Apps` (raggruppate per categoria, aggiornate all'avvio da GitHub o da winget) e i programmi **non portabili** di una cartella `Installers` (script di installazione silenziosa, aggiornamenti con winget). Le cartelle stanno accanto a `tweakdesk.exe`; le impostazioni sono in `liberdesk.json`. Il vecchio elenco dei «Programmi del PC» non è più raggiungibile dall'interfaccia.

## Estensioni Chrome: da un profilo/account a un altro (2.3.1)

In «Estensioni Chrome» scegli **«Estrai dal profilo»** (nome, account Google e cartella di ogni profilo) per estrarre solo le sue estensioni, poi **«Installa nel profilo»** per la destinazione: quelle che il profilo ha già vengono escluse e il tasto «Installa estensioni» apre le pagine del Web Store direttamente in quel profilo (`--profile-directory`). Chrome non permette di installare senza la tua conferma: in ogni pagina va premuto «Aggiungi a Chrome». L'installazione forzata con i criteri vale invece per tutti i profili del PC.

## Schede riorganizzate (2.4)

- **Impostazioni di Windows**: due sotto-schede, «Script di configurazione» (lingua, cartelle utente, Start, taskbar, attivazione, extra, voci «Apri PowerShell/Prompt qui» nel tasto destro) e «Singole impostazioni» (il catalogo di opzioni, ultima).
- **Debloat e ottimizzazione**: nuova sotto-scheda «Script di ottimizzazione» con «Ottimizza Windows», «Blocca Windows Update» e «Cerca e installa driver mancanti» (rileva i dispositivi senza driver, usa la cartella `Driver` accanto allo script e cerca su Windows Update; «Ottimizza Windows» non tocca più Windows Update).
- La scheda «Configurazione di Windows» non esiste più; le schede in alto sono 6.

## Schede (2.5)

Sei schede: **Debloat** (sotto-schede: Script di configurazione, Rimozione app e funzioni, Script di ottimizzazione, Singole impostazioni: tutto ciò che modifica il Windows in uso), **ISO Lite di Windows** (UUP dump, aggiornamenti, rimozione app e creazione dell'ISO), **Programmi**, **Estensioni Chrome**, **Pulizia e avvio**, **Backup di sistema**.

## 2.6

- Nessuna finestra PowerShell/console durante Debloat, Pulizia, Backup e gli avvii come amministratore (solo gli script che scegli di lanciare aprono la loro finestra).
- Debloat: barra di avanzamento «n di m voci» mentre applica le modifiche.
- Il tema ora è «Windows scuro, app chiare» (modalità colore personalizzata): non rende più scure le app.

## Novità 2.7

- **Blocca Windows Update** riscritto: disattiva servizi e attività, sostituisce i programmi di aggiornamento (UsoClient, MoUsoCoreWorker, WaaSMedicAgent, SIHClient, wuauclt), imposta criteri e un server inesistente, blocca hosts e firewall e crea un controllo all'avvio e ogni ora che rimette il blocco. Non esiste uno script di ripristino. Conseguenza: niente aggiornamenti di sicurezza, nemmeno per Microsoft Defender.
- **Italiano + orario** installa la lingua solo da file locali, senza scaricare nulla e senza Windows Update: cerca in `Script\Lingue` (la cartella viene creata) e nelle ISO «Languages and Optional Features» / «Language Pack» montate. Servono i file .cab/.appx italiani di Windows 11, che non si possono includere nel programma perché sono di Microsoft.
- 2.6.5: «Attivazione Windows» e «Pulizia» non riavviano più Windows Update.
- 2.7.1: la grafica usa DirectX/Vulkan (wgpu) e, solo se non c'è, OpenGL: il programma parte anche su un Windows senza driver video.
- 2.7.2: in «Programmi» ogni app mostra la sua icona (estratta dal file .exe e salvata in `%LOCALAPPDATA%\TweakDesk\icone`) al posto della lettera; «Sposta cartelle» riscritto (leggeva male le cartelle e non aggiornava il registro), con scelta del disco.
- 2.7.3: «Italiano + orario» scarica la lingua con Install-Language se mancano i file locali (non se Windows Update è bloccato) e toglie l'inglese solo dopo aver verificato che l'italiano sia installato.
- 2.7.4: in «Windows installato», la casella **«Mantieni queste scelte a ogni avvio»** crea un'attività pianificata (eseguita come SYSTEM, due minuti dopo l'avvio, nessun prompt) che riapplica da sola la selezione corrente: se Windows Update ripristina un'app, un servizio o una chiave di registro tolti, viene rimosso di nuovo al riavvio successivo senza riaprire TweakDesk. Si disattiva togliendo la spunta. Scrive un registro separato (`TweakDesk\BackupDebloat\riapplica-AAAAMMGG-HHMMSS.txt`); non crea un file «Annulla» (è automatica, non una scelta manuale da poter annullare col pulsante).
- 2.7.5: corretti due problemi visti in un registro reale durante la creazione di una ISO al livello Estremo: alcune voci (app, funzionalità, capacità di Windows) potevano risultare fallite con un fuorviante `System.OutOfMemoryException` invece del vero errore (bug noto di PowerShell nel formattare un errore non catturato quando non c'è una console); ora ogni script è racchiuso in modo da intercettare sempre l'eccezione vera. «Componenti superati (DISM ResetBase)» ora riprova automaticamente un paio di volte se DISM dà un errore temporaneo di condivisione (codice 32) subito dopo un'operazione precedente sulla stessa immagine.
- 2.7.6: visto subito dopo in un altro registro reale, sempre appena montata l'immagine: ogni voce (app, funzionalità, capacità di Windows) falliva con "Impossibile accedere al file. Il file è utilizzato da un altro processo" (antivirus o indicizzazione di Windows che scandiva i file appena estratti). Ora questi script riprovano automaticamente un paio di volte prima di arrendersi, come già per ResetBase.
- 2.7.7: nella scheda «ISO Lite di Windows», nuovo pulsante **«Interrompi e ripulisci»**: ferma a forza `dism.exe`/`oscdimg.exe` se sono rimasti bloccati (es. su un blocco file che non si risolve da solo neanche con i tentativi automatici), scarta ogni immagine ancora montata e cancella la cartella di lavoro, così si può riprovare senza chiudere TweakDesk. Funziona anche mentre una creazione è ancora in corso: fermare quei processi la fa concludere da sola invece di restare bloccata.
- 2.7.8: l'**Ambiente di ripristino (WinRE)** torna nel gruppo «Estremo» (il pulsante rapido lo seleziona di nuovo da solo; prima andava spuntato singolarmente nel gruppo Extra). Inoltre, visto che nei registri reali il blocco file su app/funzionalità/capacità a volte dura più dei tentativi automatici da solo: dopo aver montato l'immagine, prima di iniziare ad applicare le voci, TweakDesk aspetta qualche secondo per dare tempo ad antivirus/indicizzazione di Windows di finire di scandire i file appena estratti.
- 2.7.9: in un registro reale, «Interrompi e ripulisci» fermava `dism.exe`/`oscdimg.exe` ma non riusciva comunque a cancellare la cartella di lavoro ("file utilizzato da un altro processo"): a bloccarla era uno script di TweakDesk rimasto appeso (es. in attesa di un blocco file su un'app/funzionalità/capacità), non DISM. Ora «Interrompi e ripulisci» ferma a forza anche questi script (solo quelli lanciati da TweakDesk stesso, non una sessione PowerShell aperta dall'utente) e, se la cartella di lavoro risulta ancora occupata subito dopo, riprova un paio di volte prima di arrendersi.
- 2.7.10: in registri reali successivi, il blocco file su quasi ogni voce (app, funzionalità, capacità) persisteva per l'intera creazione nonostante i tentativi automatici e la pausa dopo il mount, segno di una scansione antivirus continua durante tutto il montaggio (non solo nei primi secondi). TweakDesk non può sospendere in sicurezza un antivirus di terze parti (es. Bitdefender) da script, perché la loro autodifesa è pensata apposta per impedirlo. Nella scheda ISO c'è ora un avviso che consiglia di sospendere a mano l'antivirus prima di avviare la creazione, e di riattivarlo a build finita.
- 2.7.11: trovata la vera causa del blocco file su quasi ogni voce (non l'antivirus): per tutta la creazione TweakDesk teneva caricati i rami di registro dell'immagine (`reg load` su SOFTWARE/SYSTEM), che però blocca proprio quei file — gli stessi che servono a DISM per rimuovere app, funzionalità e capacità (lo si vedeva benissimo sulla voce «Recall», che unisce un valore di registro e una funzionalità: il primo riusciva, la seconda falliva sempre con «file utilizzato da un altro processo»). Ora i rami vengono scaricati automaticamente appena serve eseguire una di queste azioni, e ricaricati solo quando serve di nuovo il registro. L'avviso sull'antivirus resta nella scheda ISO come precauzione in più, ma non dovrebbe più essere la causa principale.
- 2.7.12: con la 2.7.11 confermata su un registro reale (tutte le voci di app/funzionalità/capacità sono riuscite), è rimasto solo il componenti superati (DISM ResetBase) a fallire, stavolta con un errore diverso (0x800f0806, "operazioni in sospeso"): su un'immagine offline, DISM si rifiuta di farlo se in quella stessa sessione sono già state disattivate funzionalità o capacità non ancora confermate. Ora, per ogni edizione, «Componenti superati» viene eseguito per primo, prima di qualunque funzionalità o capacità, cosa che evita il conflitto.
- 2.7.13: anche eseguito per primo, su un'immagine reale il ResetBase ha continuato a fallire con lo stesso errore (0x800f0806): le operazioni in sospeso c'erano già nell'immagine di partenza, non le creava TweakDesk in questa sessione. È un limite noto di DISM (capita anche con altri programmi di personalizzazione offline delle immagini): certi pacchetti già integrati (tipicamente .NET) si completano solo avviando davvero il sistema, non da un semplice mount offline — non è risolvibile cambiando l'ordine delle voci o altro, da offline. Il messaggio ora lo spiega in italiano invece di mostrare solo il codice DISM, e indica come liberare comunque lo spazio dopo l'installazione (Pulizia disco → Pulisci file di sistema, oppure «dism /online /Cleanup-Image /StartComponentCleanup /ResetBase»).
- 2.7.14: non dichiarare più riuscite operazioni che Windows non ha completato. (1) Cancellazione file/cartelle: dopo `Remove-Item` si verifica che il percorso sia sparito; se resta, si segnala errore invece di `TD:1` a vuoto (stesso controllo anche su «Windows.old» nella pulizia). (2) Voci con più azioni di registro (es. «Barra: senza Chat e Widget»): il log indica quale chiave/valore è fallito e non sovrascrive più gli errori precedenti con l’ultimo. (3) `Get-WindowsCapability` usa `-ErrorAction Stop`: un errore di interrogazione non passa più per «niente da fare».
- 2.9.1: se l'immagine resta senza **Ambiente di ripristino (WinRE)**, la ISO avvia il programma di installazione precedente (quello nuovo di Windows 11 24H2+ si blocca).
- 2.9.2: `boot.wim` riesportato resta avviabile (`/Bootable`); di base `boot.wim` non viene né ripulito né ridotto; «WinSxS profonda» non tocca più le cartelle delle operazioni in sospeso.
