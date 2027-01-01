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
$Voci = @(
    @{ id = 'xbox'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Xbox e Game Bar'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.GamingApp' }
        @{ t = 'appx'; n = 'Microsoft.XboxApp' }
    ) }
    @{ id = 'xbox_ov'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Xbox: sovrapposizioni e servizi dell''app'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.XboxGamingOverlay' }
        @{ t = 'appx'; n = 'Microsoft.XboxGameOverlay' }
        @{ t = 'appx'; n = 'Microsoft.XboxIdentityProvider' }
        @{ t = 'appx'; n = 'Microsoft.XboxSpeechToTextOverlay' }
        @{ t = 'appx'; n = 'Microsoft.Xbox.TCUI' }
    ) }
    @{ id = 'teams'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Microsoft Teams'; azioni = @(
        @{ t = 'appx'; n = 'MicrosoftTeams' }
        @{ t = 'appx'; n = 'MSTeams' }
    ) }
    @{ id = 'news'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Notizie'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.BingNews' }
    ) }
    @{ id = 'weather'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Meteo'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.BingWeather' }
    ) }
    @{ id = 'solitaire'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Solitario e giochi Microsoft'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.MicrosoftSolitaireCollection' }
    ) }
    @{ id = 'clipchamp'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Clipchamp'; azioni = @(
        @{ t = 'appx'; n = 'Clipchamp.Clipchamp' }
    ) }
    @{ id = 'feedback'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Hub di Feedback'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsFeedbackHub' }
    ) }
    @{ id = 'maps'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Mappe'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsMaps' }
    ) }
    @{ id = 'movies'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Film e TV'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.ZuneVideo' }
    ) }
    @{ id = 'groove'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Groove Musica / Media Player nuovo'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.ZuneMusic' }
    ) }
    @{ id = 'phone'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Collegamento al telefono'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.YourPhone' }
        @{ t = 'appx'; n = 'MicrosoftWindows.CrossDevice' }
    ) }
    @{ id = 'mr'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Mixed Reality Portal'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.MixedReality.Portal' }
    ) }
    @{ id = 'pad'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Power Automate'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.PowerAutomateDesktop' }
    ) }
    @{ id = 'devhome'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Dev Home'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.Windows.DevHome' }
    ) }
    @{ id = 'linkedin'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'LinkedIn'; azioni = @(
        @{ t = 'appx'; n = '7EE7776C.LinkedInforWindows' }
    ) }
    @{ id = 'todo'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Microsoft To Do'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.Todos' }
    ) }
    @{ id = 'onenote'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'OneNote'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.Office.OneNote' }
    ) }
    @{ id = 'skype'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Skype'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.SkypeApp' }
    ) }
    @{ id = 'family'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Microsoft Family (Sicurezza famiglia)'; azioni = @(
        @{ t = 'appx'; n = 'MicrosoftCorporationII.MicrosoftFamily' }
    ) }
    @{ id = 'viewer3d'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Visualizzatore 3D'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.Microsoft3DViewer' }
    ) }
    @{ id = 'alarms'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Sveglie e orologio'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsAlarms' }
    ) }
    @{ id = 'mailcal'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'Posta e Calendario'; azioni = @(
        @{ t = 'appx'; n = 'microsoft.windowscommunicationsapps' }
    ) }
    @{ id = 'promo'; gruppo = 'App preinstallate'; livello = 'Sicuro'; nome = 'App pubblicitarie (Spotify, Disney+, Prime Video, TikTok, Instagram)'; azioni = @(
        @{ t = 'appx'; n = 'SpotifyAB.SpotifyMusic' }
        @{ t = 'appx'; n = 'Disney.37853FC22B2CE' }
        @{ t = 'appx'; n = 'AmazonVideo.PrimeVideo' }
        @{ t = 'appx'; n = 'BytedancePte.Ltd.TikTok' }
        @{ t = 'appx'; n = 'Facebook.InstagramBeta' }
        @{ t = 'appx'; n = 'Facebook.Facebook' }
    ) }
    @{ id = 'copilot'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Copilot'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.Copilot' }
        @{ t = 'appx'; n = 'Microsoft.Windows.Ai.Copilot.Provider' }
        @{ t = 'reg'; k = 'HKCU\Software\Policies\Microsoft\Windows\WindowsCopilot'; n = 'TurnOffWindowsCopilot'; d = '1' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot'; n = 'TurnOffWindowsCopilot'; d = '1' }
    ) }
    @{ id = 'outlook'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Outlook (nuovo)'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.OutlookForWindows' }
    ) }
    @{ id = 'sticky'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Sticky Notes'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.MicrosoftStickyNotes' }
    ) }
    @{ id = 'recorder'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Registratore vocale'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsSoundRecorder' }
    ) }
    @{ id = 'cortana'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Cortana'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.549981C3F5F10' }
    ) }
    @{ id = 'widgets'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Widget e notizie'; azioni = @(
        @{ t = 'appx'; n = 'MicrosoftWindows.Client.WebExperience' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Dsh'; n = 'AllowNewsAndInterests'; d = '0' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Feeds'; n = 'EnableFeeds'; d = '0' }
    ) }
    @{ id = 'gethelp'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Richiedi assistenza'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.GetHelp' }
    ) }
    @{ id = 'tips'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Suggerimenti'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.Getstarted' }
    ) }
    @{ id = 'officehub'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Hub di Microsoft 365'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.MicrosoftOfficeHub' }
    ) }
    @{ id = 'people'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Contatti'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.People' }
    ) }
    @{ id = 'journal'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Journal'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.MicrosoftJournal' }
    ) }
    @{ id = 'quickassist_app'; gruppo = 'App preinstallate'; livello = 'Standard'; nome = 'Assistenza rapida (app)'; azioni = @(
        @{ t = 'appx'; n = 'MicrosoftCorporationII.QuickAssist' }
    ) }
    @{ id = 'store'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Microsoft Store'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsStore' }
        @{ t = 'appx'; n = 'Microsoft.StorePurchaseApp' }
        @{ t = 'appx'; n = 'Microsoft.Services.Store.Engagement' }
    ) }
    @{ id = 'winget'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Programma di installazione app (winget)'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.DesktopAppInstaller' }
    ) }
    @{ id = 'calc'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Calcolatrice'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsCalculator' }
    ) }
    @{ id = 'photos'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Foto'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.Windows.Photos' }
    ) }
    @{ id = 'camera'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Fotocamera'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsCamera' }
    ) }
    @{ id = 'snip'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Strumento di cattura'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.ScreenSketch' }
    ) }
    @{ id = 'paint'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Paint'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.Paint' }
    ) }
    @{ id = 'notepad'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Blocco note (app)'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsNotepad' }
    ) }
    @{ id = 'terminal'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Terminale Windows'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.WindowsTerminal' }
    ) }
    @{ id = 'sechealth'; gruppo = 'App preinstallate'; livello = 'Extra'; nome = 'Sicurezza di Windows (interfaccia)'; azioni = @(
        @{ t = 'appx'; n = 'Microsoft.SecHealthUI' }
    ) }
    @{ id = 'ad_id'; gruppo = 'Privacy e telemetria'; livello = 'Sicuro'; nome = 'ID pubblicitario spento'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo'; n = 'Enabled'; d = '0' }
    ) }
    @{ id = 'suggest'; gruppo = 'Privacy e telemetria'; livello = 'Sicuro'; nome = 'Suggerimenti, consigli e app promosse nel menu Start'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SubscribedContent-338388Enabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SubscribedContent-338389Enabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SubscribedContent-338387Enabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SubscribedContent-353694Enabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SubscribedContent-353696Enabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SubscribedContent-338393Enabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SubscribedContent-310093Enabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SystemPaneSuggestionsEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SilentInstalledAppsEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'OemPreInstalledAppsEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'PreInstalledAppsEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'ContentDeliveryAllowed'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SubscribedContentEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'FeatureManagementEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'PreInstalledAppsEverEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'SoftLandingEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; n = 'RotatingLockScreenOverlayEnabled'; d = '0' }
    ) }
    @{ id = 'bing'; gruppo = 'Privacy e telemetria'; livello = 'Sicuro'; nome = 'Ricerca web (Bing) nel menu Start spenta'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Policies\Microsoft\Windows\Explorer'; n = 'DisableSearchBoxSuggestions'; d = '1' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Search'; n = 'BingSearchEnabled'; d = '0' }
    ) }
    @{ id = 'telemetry'; gruppo = 'Privacy e telemetria'; livello = 'Sicuro'; nome = 'Telemetria al minimo'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection'; n = 'AllowTelemetry'; d = '0' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection'; n = 'DoNotShowFeedbackNotifications'; d = '1' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection'; n = 'DisableEnterpriseAuthProxy'; d = '1' }
    ) }
    @{ id = 'wer'; gruppo = 'Privacy e telemetria'; livello = 'Sicuro'; nome = 'Segnalazione errori spenta'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting'; n = 'Disabled'; d = '1' }
    ) }
    @{ id = 'activity'; gruppo = 'Privacy e telemetria'; livello = 'Standard'; nome = 'Cronologia attività spenta'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\System'; n = 'EnableActivityFeed'; d = '0' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\System'; n = 'PublishUserActivities'; d = '0' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\System'; n = 'UploadUserActivities'; d = '0' }
    ) }
    @{ id = 'recall'; gruppo = 'Privacy e telemetria'; livello = 'Standard'; nome = 'Recall (istantanee dell''attività) spento'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI'; n = 'DisableAIDataAnalysis'; d = '1' }
        @{ t = 'feature'; n = 'Recall' }
    ) }
    @{ id = 'inking'; gruppo = 'Privacy e telemetria'; livello = 'Standard'; nome = 'Raccolta di scrittura e digitazione spenta'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\InputPersonalization'; n = 'RestrictImplicitTextCollection'; d = '1' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\InputPersonalization'; n = 'RestrictImplicitInkCollection'; d = '1' }
    ) }
    @{ id = 'spotlight'; gruppo = 'Privacy e telemetria'; livello = 'Standard'; nome = 'Windows Spotlight e consigli sulla schermata di blocco'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Policies\Microsoft\Windows\CloudContent'; n = 'DisableWindowsSpotlightFeatures'; d = '1' }
        @{ t = 'reg'; k = 'HKCU\Software\Policies\Microsoft\Windows\CloudContent'; n = 'DisableWindowsConsumerFeatures'; d = '1' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent'; n = 'DisableWindowsConsumerFeatures'; d = '1' }
    ) }
    @{ id = 'edge_nag'; gruppo = 'Privacy e telemetria'; livello = 'Standard'; nome = 'Edge: niente prima esecuzione né consigli'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Edge'; n = 'HideFirstRunExperience'; d = '1' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Edge'; n = 'ShowRecommendationsEnabled'; d = '0' }
    ) }
    @{ id = 'delivery_opt'; gruppo = 'Privacy e telemetria'; livello = 'Standard'; nome = 'Ottimizzazione recapito: niente scambio di aggiornamenti con altri PC'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization'; n = 'DODownloadMode'; d = '0' }
    ) }
    @{ id = 'first_logon'; gruppo = 'Interfaccia'; livello = 'Sicuro'; nome = 'Senza animazione al primo accesso'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'; n = 'EnableFirstLogonAnimation'; d = '0' }
    ) }
    @{ id = 'ctx'; gruppo = 'Interfaccia'; livello = 'Sicuro'; nome = 'Menu contestuale classico (tasto destro completo)'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32'; n = ''; d = '' }
    ) }
    @{ id = 'ext'; gruppo = 'Interfaccia'; livello = 'Sicuro'; nome = 'Estensioni dei file visibili'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; n = 'HideFileExt'; d = '0' }
    ) }
    @{ id = 'thispc'; gruppo = 'Interfaccia'; livello = 'Sicuro'; nome = 'Esplora risorse si apre su «Questo PC»'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; n = 'LaunchTo'; d = '1' }
    ) }
    @{ id = 'task_chat'; gruppo = 'Interfaccia'; livello = 'Sicuro'; nome = 'Barra: senza Chat e Widget'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; n = 'TaskbarMn'; d = '0' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Dsh'; n = 'AllowNewsAndInterests'; d = '0' }
    ) }
    @{ id = 'task_left'; gruppo = 'Interfaccia'; livello = 'Standard'; nome = 'Barra delle applicazioni a sinistra'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; n = 'TaskbarAl'; d = '0' }
    ) }
    @{ id = 'start_recs'; gruppo = 'Interfaccia'; livello = 'Standard'; nome = 'Start senza consigli e file recenti'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; n = 'Start_TrackDocs'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; n = 'Start_IrisRecommendations'; d = '0' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\Explorer'; n = 'HideRecommendedSection'; d = '1' }
    ) }
    @{ id = 'dark'; gruppo = 'Interfaccia'; livello = 'Standard'; nome = 'Windows scuro, app chiare'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; n = 'AppsUseLightTheme'; d = '1' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; n = 'SystemUsesLightTheme'; d = '0' }
    ) }
    @{ id = 'hidden'; gruppo = 'Interfaccia'; livello = 'Standard'; nome = 'File nascosti visibili'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; n = 'Hidden'; d = '1' }
    ) }
    @{ id = 'bg_apps'; gruppo = 'Prestazioni'; livello = 'Standard'; nome = 'App dello Store in background spente'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'; n = 'LetAppsRunInBackground'; d = '2' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications'; n = 'GlobalUserDisabled'; d = '1' }
    ) }
    @{ id = 'fx'; gruppo = 'Prestazioni'; livello = 'Sicuro'; nome = 'Effetti visivi ridotti'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects'; n = 'VisualFXSetting'; d = '2' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; n = 'EnableTransparency'; d = '0' }
        @{ t = 'reg'; k = 'HKCU\Control Panel\Desktop'; n = 'MenuShowDelay'; d = '0' }
    ) }
    @{ id = 'startdelay'; gruppo = 'Prestazioni'; livello = 'Sicuro'; nome = 'Nessun ritardo di avvio dei programmi'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize'; n = 'StartupDelayInMSec'; d = '0' }
    ) }
    @{ id = 'power'; gruppo = 'Prestazioni'; livello = 'Sicuro'; nome = 'Piano energetico «Prestazioni elevate»'; azioni = @(
        @{ t = 'powerplan'; n = 'piano energetico' }
    ) }
    @{ id = 'reserved_storage'; gruppo = 'Prestazioni'; livello = 'Standard'; nome = 'Riserva di spazio di Windows spenta (libera alcuni GB)'; azioni = @(
        @{ t = 'altro'; n = 'dism /Online /Set-ReservedStorageState /State:Disabled' }
    ) }
    @{ id = 'gamemode'; gruppo = 'Prestazioni'; livello = 'Standard'; nome = 'Modalità gioco attiva'; azioni = @(
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\GameBar'; n = 'AutoGameModeEnabled'; d = '1' }
        @{ t = 'reg'; k = 'HKCU\Software\Microsoft\GameBar'; n = 'AllowAutoGameMode'; d = '1' }
    ) }
    @{ id = 'hibernate'; gruppo = 'Prestazioni'; livello = 'Standard'; nome = 'Ibernazione e avvio rapido spenti'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SYSTEM\CurrentControlSet\Control\Power'; n = 'HibernateEnabled'; d = '0' }
        @{ t = 'reg'; k = 'HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power'; n = 'HiberbootEnabled'; d = '0' }
    ) }
    @{ id = 'svc_telemetry'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Servizi di telemetria (DiagTrack, dmwappushservice)'; azioni = @(
        @{ t = 'svc'; n = 'DiagTrack'; d = 4 }
        @{ t = 'svc'; n = 'dmwappushservice'; d = 4 }
    ) }
    @{ id = 'svc_wer'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Servizio di segnalazione errori'; azioni = @(
        @{ t = 'svc'; n = 'WerSvc'; d = 4 }
    ) }
    @{ id = 'svc_xbox'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Servizi Xbox'; azioni = @(
        @{ t = 'svc'; n = 'XblAuthManager'; d = 4 }
        @{ t = 'svc'; n = 'XblGameSave'; d = 4 }
        @{ t = 'svc'; n = 'XboxGipSvc'; d = 4 }
        @{ t = 'svc'; n = 'XboxNetApiSvc'; d = 4 }
    ) }
    @{ id = 'svc_misc'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Fax, mappe scaricate, demo per i negozi'; azioni = @(
        @{ t = 'svc'; n = 'Fax'; d = 4 }
        @{ t = 'svc'; n = 'MapsBroker'; d = 4 }
        @{ t = 'svc'; n = 'RetailDemo'; d = 4 }
    ) }
    @{ id = 'tasks_telemetry'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Attività pianificate di telemetria e compatibilità'; azioni = @(
        @{ t = 'task'; n = '\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser' }
        @{ t = 'task'; n = '\Microsoft\Windows\Application Experience\ProgramDataUpdater' }
        @{ t = 'task'; n = '\Microsoft\Windows\Customer Experience Improvement Program\Consolidator' }
        @{ t = 'task'; n = '\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip' }
        @{ t = 'task'; n = '\Microsoft\Windows\Feedback\Siuf\DmClient' }
        @{ t = 'task'; n = '\Microsoft\Windows\Feedback\Siuf\DmClientOnScenarioDownload' }
        @{ t = 'task'; n = '\Microsoft\Windows\Windows Error Reporting\QueueReporting' }
    ) }
    @{ id = 'svc_sysmain'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'SysMain (Superfetch): niente precaricamento in background'; azioni = @(
        @{ t = 'svc'; n = 'SysMain'; d = 4 }
    ) }
    @{ id = 'svc_search'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Indicizzazione di Windows Search spenta'; azioni = @(
        @{ t = 'svc'; n = 'WSearch'; d = 4 }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search'; n = 'AllowCloudSearch'; d = '0' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search'; n = 'PreventIndexOnBattery'; d = '1' }
    ) }
    @{ id = 'svc_diag'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Servizi di diagnostica e compatibilità programmi'; azioni = @(
        @{ t = 'svc'; n = 'PcaSvc'; d = 4 }
        @{ t = 'svc'; n = 'DPS'; d = 4 }
        @{ t = 'svc'; n = 'WdiServiceHost'; d = 4 }
        @{ t = 'svc'; n = 'WdiSystemHost'; d = 4 }
        @{ t = 'svc'; n = 'diagsvc'; d = 4 }
    ) }
    @{ id = 'svc_unused'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Posizione, hotspot, telefono, registro remoto, Insider, condivisione multimediale, tastiera touch'; azioni = @(
        @{ t = 'svc'; n = 'lfsvc'; d = 4 }
        @{ t = 'svc'; n = 'icssvc'; d = 4 }
        @{ t = 'svc'; n = 'PhoneSvc'; d = 4 }
        @{ t = 'svc'; n = 'TapiSrv'; d = 4 }
        @{ t = 'svc'; n = 'RemoteRegistry'; d = 4 }
        @{ t = 'svc'; n = 'wisvc'; d = 4 }
        @{ t = 'svc'; n = 'WMPNetworkSvc'; d = 4 }
        @{ t = 'svc'; n = 'TabletInputService'; d = 4 }
    ) }
    @{ id = 'tasks_maint'; gruppo = 'Servizi e attività pianificate'; livello = 'Standard'; nome = 'Attività pianificate di manutenzione e diagnostica'; azioni = @(
        @{ t = 'task'; n = '\Microsoft\Windows\Application Experience\StartupAppTask' }
        @{ t = 'task'; n = '\Microsoft\Windows\Application Experience\PcaPatchDbTask' }
        @{ t = 'task'; n = '\Microsoft\Windows\Application Experience\MareBackup' }
        @{ t = 'task'; n = '\Microsoft\Windows\Autochk\Proxy' }
        @{ t = 'task'; n = '\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector' }
        @{ t = 'task'; n = '\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticResolver' }
        @{ t = 'task'; n = '\Microsoft\Windows\Maintenance\WinSAT' }
        @{ t = 'task'; n = '\Microsoft\Windows\Power Efficiency Diagnostics\AnalyzeSystem' }
        @{ t = 'task'; n = '\Microsoft\Windows\Shell\FamilySafetyMonitor' }
        @{ t = 'task'; n = '\Microsoft\Windows\Shell\FamilySafetyRefreshTask' }
        @{ t = 'task'; n = '\Microsoft\Windows\CloudExperienceHost\CreateObjectTask' }
        @{ t = 'task'; n = '\Microsoft\Windows\Maps\MapsToastTask' }
        @{ t = 'task'; n = '\Microsoft\Windows\Maps\MapsUpdateTask' }
        @{ t = 'task'; n = '\Microsoft\Windows\Windows Media Sharing\UpdateLibrary' }
        @{ t = 'task'; n = '\Microsoft\Windows\Work Folders\Work Folders Logon Synchronization' }
        @{ t = 'task'; n = '\Microsoft\Windows\Work Folders\Work Folders Maintenance Work' }
        @{ t = 'task'; n = '\Microsoft\Windows\PI\Sqm-Tasks' }
        @{ t = 'task'; n = '\Microsoft\Windows\NetTrace\GatherNetworkInfo' }
        @{ t = 'task'; n = '\Microsoft\Windows\Device Information\Device' }
        @{ t = 'task'; n = '\Microsoft\Windows\Device Information\Device User' }
        @{ t = 'task'; n = '\Microsoft\Windows\Feedback\Siuf\*' }
        @{ t = 'task'; n = '\Microsoft\Windows\Flighting\FeatureConfig\*' }
        @{ t = 'task'; n = '\Microsoft\Windows\Subscription\EnableLicenseAcquisition' }
        @{ t = 'task'; n = '\Microsoft\Windows\UNP\RunUpdateNotificationMgr' }
    ) }
    @{ id = 'svc_update'; gruppo = 'Servizi e attività pianificate'; livello = 'Estremo'; nome = 'Windows Update disattivato'; azioni = @(
        @{ t = 'svc'; n = 'wuauserv'; d = 4 }
        @{ t = 'svc'; n = 'UsoSvc'; d = 4 }
        @{ t = 'svc'; n = 'WaaSMedicSvc'; d = 4 }
        @{ t = 'svc'; n = 'DoSvc'; d = 4 }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU'; n = 'NoAutoUpdate'; d = '1' }
        @{ t = 'task'; n = '\Microsoft\Windows\WindowsUpdate\*' }
    ) }
    @{ id = 'defender'; gruppo = 'Servizi e attività pianificate'; livello = 'Estremo'; nome = 'Microsoft Defender disattivato'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows Defender'; n = 'DisableAntiSpyware'; d = '1' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection'; n = 'DisableRealtimeMonitoring'; d = '1' }
        @{ t = 'svc'; n = 'WinDefend'; d = 4 }
        @{ t = 'svc'; n = 'WdNisSvc'; d = 4 }
        @{ t = 'svc'; n = 'Sense'; d = 4 }
        @{ t = 'svc'; n = 'WdFilter'; d = 4 }
        @{ t = 'svc'; n = 'WdNisDrv'; d = 4 }
        @{ t = 'svc'; n = 'WdBoot'; d = 4 }
        @{ t = 'svc'; n = 'SecurityHealthService'; d = 4 }
    ) }
    @{ id = 'smartscreen'; gruppo = 'Servizi e attività pianificate'; livello = 'Estremo'; nome = 'SmartScreen spento'; azioni = @(
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\System'; n = 'EnableSmartScreen'; d = '0' }
    ) }
    @{ id = 'svc_store'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'Servizi dello Store'; azioni = @(
        @{ t = 'svc'; n = 'InstallService'; d = 4 }
        @{ t = 'svc'; n = 'WSService'; d = 4 }
        @{ t = 'svc'; n = 'LicenseManager'; d = 4 }
        @{ t = 'task'; n = '\Microsoft\Windows\InstallService\*' }
    ) }
    @{ id = 'svc_bits'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'BITS (download in background)'; azioni = @(
        @{ t = 'svc'; n = 'BITS'; d = 4 }
    ) }
    @{ id = 'svc_spooler'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'Spooler di stampa'; azioni = @(
        @{ t = 'svc'; n = 'Spooler'; d = 4 }
    ) }
    @{ id = 'svc_themes'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'Servizio Temi'; azioni = @(
        @{ t = 'svc'; n = 'Themes'; d = 4 }
    ) }
    @{ id = 'svc_hello'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'Servizio biometrico'; azioni = @(
        @{ t = 'svc'; n = 'WbioSrvc'; d = 4 }
    ) }
    @{ id = 'svc_seclogon'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'Accesso secondario'; azioni = @(
        @{ t = 'svc'; n = 'seclogon'; d = 4 }
    ) }
    @{ id = 'svc_edgeupdate'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'Aggiornamento automatico di Edge'; azioni = @(
        @{ t = 'svc'; n = 'edgeupdate'; d = 4 }
        @{ t = 'svc'; n = 'edgeupdatem'; d = 4 }
        @{ t = 'task'; n = '\MicrosoftEdgeUpdate*' }
    ) }
    @{ id = 'svc_vpn'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'VPN integrata di Windows (RasMan, RemoteAccess)'; azioni = @(
        @{ t = 'svc'; n = 'RasMan'; d = 4 }
        @{ t = 'svc'; n = 'RemoteAccess'; d = 4 }
    ) }
    @{ id = 'svc_trkwks'; gruppo = 'Servizi e attività pianificate'; livello = 'Extra'; nome = 'Manutenzione collegamenti distribuiti (TrkWks)'; azioni = @(
        @{ t = 'svc'; n = 'TrkWks'; d = 4 }
    ) }
    @{ id = 'onedrive'; gruppo = 'Componenti di Windows'; livello = 'Standard'; nome = 'OneDrive'; azioni = @(
        @{ t = 'regdel'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run'; n = 'OneDriveSetup' }
        @{ t = 'delete'; n = 'System32\OneDriveSetup.exe' }
        @{ t = 'delete'; n = 'SysWOW64\OneDriveSetup.exe' }
        @{ t = 'reg'; k = 'HKLM\SOFTWARE\Policies\Microsoft\Windows\OneDrive'; n = 'DisableFileSyncNGSC'; d = '1' }
        @{ t = 'regdel'; k = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run'; n = 'OneDrive' }
        @{ t = 'task'; n = '\OneDrive*' }
    ) }
    @{ id = 'ie'; gruppo = 'Componenti di Windows'; livello = 'Standard'; nome = 'Internet Explorer'; azioni = @(
        @{ t = 'capability'; n = 'Browser.InternetExplorer' }
        @{ t = 'feature'; n = 'Internet-Explorer-Optional-amd64' }
    ) }
    @{ id = 'wmp'; gruppo = 'Componenti di Windows'; livello = 'Standard'; nome = 'Windows Media Player (classico)'; azioni = @(
        @{ t = 'capability'; n = 'Media.WindowsMediaPlayer' }
        @{ t = 'feature'; n = 'WindowsMediaPlayer' }
    ) }
    @{ id = 'quickassist'; gruppo = 'Componenti di Windows'; livello = 'Standard'; nome = 'Assistenza rapida'; azioni = @(
        @{ t = 'capability'; n = 'App.Support.QuickAssist' }
    ) }
    @{ id = 'steps'; gruppo = 'Componenti di Windows'; livello = 'Standard'; nome = 'Registratore azioni, WordPad, PowerShell ISE'; azioni = @(
        @{ t = 'capability'; n = 'App.StepsRecorder' }
        @{ t = 'capability'; n = 'Microsoft.Windows.WordPad' }
        @{ t = 'capability'; n = 'Microsoft.Windows.PowerShell.ISE' }
    ) }
    @{ id = 'ps2'; gruppo = 'Componenti di Windows'; livello = 'Standard'; nome = 'PowerShell 2.0 (vecchio e insicuro)'; azioni = @(
        @{ t = 'feature'; n = 'MicrosoftWindowsPowerShellV2Root' }
        @{ t = 'feature'; n = 'MicrosoftWindowsPowerShellV2' }
    ) }
    @{ id = 'edge'; gruppo = 'Componenti di Windows'; livello = 'Estremo'; nome = 'Microsoft Edge'; azioni = @(
        @{ t = 'delete'; n = '..\Program Files (x86)\Microsoft\Edge' }
        @{ t = 'delete'; n = '..\Program Files (x86)\Microsoft\EdgeCore' }
        @{ t = 'delete'; n = '..\Program Files (x86)\Microsoft\EdgeUpdate' }
        @{ t = 'svc'; n = 'edgeupdate'; d = 4 }
        @{ t = 'svc'; n = 'edgeupdatem'; d = 4 }
        @{ t = 'task'; n = '\MicrosoftEdgeUpdate*' }
    ) }
    @{ id = 'hyperv'; gruppo = 'Componenti di Windows'; livello = 'Estremo'; nome = 'Hyper-V, Sandbox e Piattaforma macchina virtuale'; azioni = @(
        @{ t = 'feature'; n = 'Microsoft-Hyper-V-All' }
        @{ t = 'feature'; n = 'Containers-DisposableClientVM' }
        @{ t = 'feature'; n = 'VirtualMachinePlatform' }
    ) }
    @{ id = 'wsl'; gruppo = 'Componenti di Windows'; livello = 'Estremo'; nome = 'Sottosistema Windows per Linux'; azioni = @(
        @{ t = 'feature'; n = 'Microsoft-Windows-Subsystem-Linux' }
    ) }
    @{ id = 'legacy_net'; gruppo = 'Componenti di Windows'; livello = 'Estremo'; nome = 'SMB1, Telnet, TFTP, Work Folders, XPS'; azioni = @(
        @{ t = 'feature'; n = 'SMB1Protocol' }
        @{ t = 'feature'; n = 'TelnetClient' }
        @{ t = 'feature'; n = 'TFTP' }
        @{ t = 'feature'; n = 'WorkFolders-Client' }
        @{ t = 'feature'; n = 'Printing-XPSServices-Features' }
    ) }
    @{ id = 'fax'; gruppo = 'Componenti di Windows'; livello = 'Estremo'; nome = 'Fax e scanner di Windows'; azioni = @(
        @{ t = 'feature'; n = 'FaxServicesClientPackage' }
    ) }
    @{ id = 'winre'; gruppo = 'Componenti di Windows'; livello = 'Estremo'; nome = 'Ambiente di ripristino (WinRE)'; azioni = @(
        @{ t = 'delete'; n = 'System32\Recovery\Winre.wim' }
    ) }
    @{ id = 'lang_extra'; gruppo = 'Componenti di Windows'; livello = 'Extra'; nome = 'Riconoscimento vocale, scrittura a mano, OCR e sintesi vocale'; azioni = @(
        @{ t = 'capability'; n = 'Language.Handwriting' }
        @{ t = 'capability'; n = 'Language.OCR' }
        @{ t = 'capability'; n = 'Language.Speech' }
        @{ t = 'capability'; n = 'Language.TextToSpeech' }
    ) }
    @{ id = 'hello'; gruppo = 'Componenti di Windows'; livello = 'Extra'; nome = 'Windows Hello (viso e impronte)'; azioni = @(
        @{ t = 'capability'; n = 'Hello.Face' }
        @{ t = 'capability'; n = 'Hello.Face.Migration' }
    ) }
    @{ id = 'clean_files'; gruppo = 'Pulizia dell''immagine'; livello = 'Standard'; nome = 'File inutili (temporanei, log, Panther, download di aggiornamento)'; azioni = @(
        @{ t = 'delete'; n = 'Logs\*' }
        @{ t = 'delete'; n = 'Temp\*' }
        @{ t = 'delete'; n = 'Panther\*' }
        @{ t = 'delete'; n = 'SoftwareDistribution\Download\*' }
        @{ t = 'delete'; n = 'System32\LogFiles\*' }
        @{ t = 'delete'; n = 'Prefetch\*' }
    ) }
    @{ id = 'clean_backup'; gruppo = 'Pulizia dell''immagine'; livello = 'Standard'; nome = 'Cartella di backup di WinSxS'; azioni = @(
        @{ t = 'delete'; n = 'WinSxS\Backup\*' }
    ) }
    @{ id = 'resetbase'; gruppo = 'Pulizia dell''immagine'; livello = 'Standard'; nome = 'Componenti superati (DISM ResetBase)'; azioni = @(
        @{ t = 'altro'; n = 'pulizia dei componenti (ResetBase)' }
    ) }
    @{ id = 'net_light'; gruppo = 'Pulizia dell''immagine'; livello = 'Standard'; nome = 'Cache di .NET (immagini native)'; azioni = @(
        @{ t = 'delete'; n = 'assembly\NativeImages_*' }
    ) }
    @{ id = 'wu_complete'; gruppo = 'Pulizia dell''immagine'; livello = 'Estremo'; nome = 'File di Windows Update (pulizia completa)'; azioni = @(
        @{ t = 'delete'; n = 'SoftwareDistribution\*' }
        @{ t = 'delete'; n = 'servicing\LCU' }
        @{ t = 'delete'; n = 'Logs\CBS\*' }
    ) }
    @{ id = 'winsxs_deep'; gruppo = 'Pulizia dell''immagine'; livello = 'Estremo'; nome = 'WinSxS: cache e cartelle temporanee (oltre DISM)'; azioni = @(
        @{ t = 'delete'; n = 'WinSxS\ManifestCache\*' }
        @{ t = 'delete'; n = 'WinSxS\Temp\*' }
        @{ t = 'delete'; n = 'WinSxS\InstallTemp\*' }
        @{ t = 'delete'; n = 'WinSxS\Backup\*' }
    ) }
)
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
