# Centre de contrôle

**Ventilation, modes d'énergie et clavier rétroéclairé pour PC portables sous Linux.**
Une application de bureau légère (Rust, GTK 4, libadwaita) qui remplace les logiciels « gaming » des constructeurs, comme AWCC chez Dell/Alienware, sans service qui tourne en root.

> 🤖 **Ce logiciel a été écrit par une intelligence artificielle.** Le code est de Claude (Anthropic), sur l'idée et sous la direction de **Namtar helioskia**. Il n'a pas été écrit à la main par un développeur. Voir [NOTICE](NOTICE).
>
> 🔧 **Le projet n'est pas maintenu** par son créateur. Il est partagé tel quel : **les forks sont les bienvenus** pour le faire évoluer, l'adapter à d'autres machines ou l'empaqueter. Voir [CONTRIBUER.md](rust-panneau-de-controle/CONTRIBUER.md).

*English: a small Linux control center for laptop fans, power profiles and keyboard backlight (Rust + GTK 4). The code was written by Claude, an AI by Anthropic, from an idea by Namtar helioskia. Unmaintained: forks welcome. Forks must keep the NOTICE file (Apache-2.0).*

![Onglet Ventilation](rust-panneau-de-controle/captures/centre-controle.png)

## Ce qu'il fait

- **Températures** du processeur et de la carte graphique, chaque seconde, sans figer la fenêtre.
- **Modes d'énergie** du constructeur (Silencieux, Équilibré, Performance, Performance max / G-mode, Frais, Manuel) : seuls ceux que ton PC propose apparaissent.
- **Ventilateurs** : vitesse en direct ; boost réglable à la main sur les Dell G-series et Alienware.
- **Turbo du processeur** (Intel et AMD) : le couper rend le PC plus frais et plus silencieux.
- **Autres capteurs** trouvés sur la machine : SSD, mémoire, batterie, sondes du constructeur, avec leurs vraies références.
- **Clavier rétroéclairé Alienware AW-ELC** : effets, couleurs, luminosité (enregistrés dans le clavier, sans OpenRGB).
- **Icône près de l'horloge** avec la température, et menu des modes.
- **Ligne de commande** et **sortie JSON** pour l'utiliser depuis d'autres programmes.

## Avec quels PC ?

Tout est **détecté sur la machine** : rien n'est écrit en dur pour un modèle.

| Fonction | Marche avec |
|---|---|
| Températures processeur | Intel (coretemp), AMD (k10temp, zenpower), ARM |
| Carte graphique | NVIDIA (nvidia-smi), AMD (amdgpu), Intel ; jamais réveillée pour être lue |
| Modes d'énergie | Tout PC dont le noyau expose `platform_profile` : Dell, Alienware, Lenovo, HP, Asus, Acer, MSI… ; sinon power-profiles-daemon seul |
| Vitesse des ventilateurs | Pilotes Dell, ThinkPad, Asus, HP, MSI, Legion…, et cartes mères de PC fixes |
| Boost manuel des ventilateurs | Dell G-series et Alienware (pilote `alienware-wmi`) |
| Clavier rétroéclairé | Alienware AW-ELC (Dell G15/G16, Alienware) |
| Touche G (Fn+F9) | Dell G16 7630 (à adapter pour d'autres modèles : voir DOCUMENTATION.md) |

Testé sur un **Dell G16 7630** (Intel i9-13900HX, RTX 4070) sous Manjaro / KDE Plasma 6. Les autres machines sont prises en charge par la détection, sans avoir été essayées.

Pour voir ce que l'application trouve sur ton PC : `centre-controle materiel`.

## Installation

### 1. Les outils pour compiler (une seule fois)

Il faut **Rust 1.85 ou plus**, **GTK 4.12+** et **libadwaita 1.5+**.

| Distribution | Commande |
|---|---|
| Arch, Manjaro, EndeavourOS | `sudo pacman -S --needed rust gtk4 libadwaita pkgconf base-devel` |
| Ubuntu 24.04+, Debian 13+, Linux Mint 22+, Pop!_OS 24.04 | `sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev` puis Rust par [rustup.rs](https://rustup.rs) |
| Fedora 40+ | `sudo dnf install gcc pkgconf-pkg-config gtk4-devel libadwaita-devel` puis Rust par [rustup.rs](https://rustup.rs) (ou `sudo dnf install cargo`) |
| openSUSE Tumbleweed | `sudo zypper install gcc pkgconf gtk4-devel libadwaita-devel rust cargo` |

Sur Ubuntu et Debian, le Rust des dépôts peut être trop ancien : [rustup.rs](https://rustup.rs) donne toujours une version à jour.

### 2. Compiler et installer

```sh
git clone <adresse de ce dépôt>
cd centre-controle/rust-panneau-de-controle
./installer.sh
```

Le script installe tout **pour ton utilisateur, sans sudo** : le programme dans `~/.local/bin`, l'icône, l'entrée du menu et le démarrage automatique. Il affiche ensuite **les quelques commandes sudo à lancer une seule fois** pour les droits (règles udev). Sans elles, l'application affiche tout mais ne peut rien changer.

Pour tout retirer : `./installer.sh --desinstaller`.

### Paquet Arch / Manjaro

```sh
cd centre-controle/rust-panneau-de-controle/paquets/arch
./fabriquer.sh
sudo pacman -U centre-controle-*.pkg.tar.zst
sudo usermod -aG power $USER     # puis ferme et rouvre la session
```

Le paquet installe tout dans le système, droits udev compris : rien à copier à la main.

### Archive prête à installer

`./paquet.sh` fabrique une archive avec le programme compilé, à installer sans Rust par `./installer.sh`. Elle marche sur des distributions aussi récentes ou plus que celle où elle a été fabriquée.

### Utile selon ton matériel

- **power-profiles-daemon** (ou **tuned-ppd** sur Fedora) : garde l'icône batterie du bureau d'accord avec le mode choisi.
- **nvidia-utils** (`nvidia-smi`) : puissance et température des cartes NVIDIA.
- **bluez** : touche Bluetooth. **dmidecode** : marque de la mémoire (`sudo centre-controle memoire`, une fois).
- **GNOME** : l'icône près de l'horloge demande l'extension « AppIndicator ». Les raccourcis de l'onglet Clavier sont ceux de **KDE Plasma**.

## Documentation

| Fichier | Pour qui |
|---|---|
| [DOCUMENTATION.md](rust-panneau-de-controle/DOCUMENTATION.md) | Utilisation : modes, ligne de commande, droits, dépannage |
| [INTEGRER.md](rust-panneau-de-controle/INTEGRER.md) | Utiliser le cœur dans une autre suite logicielle (Rust, JSON, autre langage) |
| [CONTRIBUER.md](rust-panneau-de-controle/CONTRIBUER.md) | Forker, ajouter une marque, personnaliser « À propos », règles des crédits |
| [WINDOWS.md](rust-panneau-de-controle/WINDOWS.md) | Pistes pour une future version Windows (non commencée) |
| [ENVOYER-SUR-GITHUB.md](ENVOYER-SUR-GITHUB.md) | Mettre le dossier en ligne sur GitHub |

## Contenu du dépôt

| Dossier | Rôle |
|---|---|
| `rust-panneau-de-controle/` | **L'application actuelle** (Rust) : le cœur `noyau/`, l'interface `appli/`, les règles système, l'installateur |

## Licence et crédits

Licence **Apache 2.0** ([LICENCE](LICENCE)). Toute copie ou version modifiée doit garder le fichier [NOTICE](NOTICE), qui dit que le code a été écrit par une IA (Claude, d'Anthropic). Citer Namtar helioskia, à l'origine de l'idée, est apprécié.
