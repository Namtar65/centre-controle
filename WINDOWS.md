# Pistes pour une version Windows

**Rien n'est commencé ni testé.** Le créateur du dépôt ne fera pas de version Windows. Ce fichier rassemble des pistes pour qui voudrait s'y lancer dans un fork. Toutes sont **à vérifier sur un vrai PC**.

## Ce qui est déjà prêt

- **Le trait `Plateforme`** (`noyau/src/lib.rs`) : l'interface ne parle au matériel que par lui. Une version Windows n'a qu'à l'implémenter.
- **`noyau/src/windows.rs`** : une implémentation vide, compilée seulement sous Windows, avec une piste dans chaque méthode. `plateforme()` la choisit automatiquement sous Windows.
- **Le noyau** : les parties propres à Linux (clavier par hidraw, relevé de la mémoire) sont réservées à Unix pour que le reste compile ailleurs. **Cela n'a jamais été essayé** : la première étape sera `cargo build` sous Windows et la correction des erreurs.
- **L'interface GTK 4** existe sous Windows (MSYS2, gvsbuild). Deux morceaux de `appli/` sont propres à Linux et devront être remplacés ou désactivés : l'icône près de l'horloge (`tray.rs`, protocole StatusNotifierItem → icône de la zone de notification Windows) et la touche G (`touche_g.rs`, lecture de /dev/input). Les raccourcis (`raccourcis.rs`) parlent à KDE : à remplacer.

## Approche suggérée : PowerShell et WMI

Le code Linux lance déjà `nvidia-smi` et lit sa sortie. Sous Windows, on peut faire de même avec PowerShell, qui renvoie du JSON :

```rust
let sortie = std::process::Command::new("powershell")
    .args(["-NoProfile", "-Command", "Get-CimInstance Win32_Processor | Select-Object Name | ConvertTo-Json"])
    .output()?;
```

Plus tard, on pourra passer à un accès WMI direct (crate `wmi`) pour aller plus vite.

| Besoin | Pistes (à vérifier) |
|---|---|
| Constructeur, modèle | `Get-CimInstance Win32_ComputerSystem` (`Manufacturer`, `Model`) |
| Processeur | `Get-CimInstance Win32_Processor` (`Name`) |
| Cartes graphiques | `Get-CimInstance Win32_VideoController` |
| Mémoire | `Get-CimInstance Win32_PhysicalMemory` (`Manufacturer`, `Capacity`, `PartNumber`) : sans droits administrateur, contrairement à Linux |
| Carte NVIDIA | `nvidia-smi.exe` : même requête que `systeme.rs` (fonction `graphique`) |
| Températures | `Get-CimInstance -Namespace root/WMI -ClassName MSAcpi_ThermalZoneTemperature` (droits administrateur, valeurs pas toujours présentes) ; sinon l'espace WMI publié par LibreHardwareMonitor quand il tourne |
| Modes et ventilateurs Dell/Alienware | Interface WMI du firmware « WMAX », celle d'AWCC et du pilote Linux `alienware-wmi` (GUID `A70591CE-A997-11DA-B012-B622A1EF5492`). Les numéros de méthodes et d'arguments sont documentés dans le code du pilote Linux (`drivers/platform/x86/dell/alienware-wmi-wmax.c`). Sous Windows, la classe s'appelle en principe `AWCCWmiMethodFunction` dans `root\WMI` : vérifier avec `Get-CimClass -Namespace root/WMI | Where-Object CimClassName -like '*AWCC*'` |
| Autres marques | Lenovo : WMI `LENOVO_GAMEZONE_DATA` ; Asus : Armoury Crate (`ATKACPI`) ; HP : `hpqBIntM` — toutes à confirmer |
| Turbo du processeur | `powercfg /setacvalueindex SCHEME_CURRENT SUB_PROCESSOR PERFBOOSTMODE 0` puis `powercfg /setactive SCHEME_CURRENT` |
| Plans d'énergie | `powercfg /list`, `powercfg /setactive <GUID>` |
| Clavier AW-ELC | Même protocole HID que `clavier.rs` (paquets de 33 octets) ; ouvrir le périphérique avec la crate `hidapi` au lieu de /dev/hidraw |

## Droits

Écrire dans le WMI du firmware demande en général les droits administrateur. Comme sous Linux, évite que toute l'interface tourne en administrateur : un petit service Windows (ou une tâche planifiée) qui applique les réglages, et l'interface qui lui parle, est plus sûr.

## Prudence

Une mauvaise valeur envoyée au firmware peut figer les ventilateurs. Commence par **lire** (températures, mode actuel) avant d'**écrire**, et compare avec ce que fait AWCC.
