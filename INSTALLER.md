# Installer le Centre de contrôle avec le paquet Arch / Manjaro

Ce dossier contient tout ce qu'il faut :

| Fichier | Rôle |
|---|---|
| `centre-controle-2.1.0-1-x86_64.pkg.tar.zst` | Le paquet prêt à installer (après `./fabriquer.sh`) |
| `PKGBUILD` | La recette du paquet |
| `centre-controle.install` | Message affiché après l'installation |
| `fabriquer.sh` | Refait le paquet à partir du dépôt git |

## Installer

Ouvre un terminal **dans ce dossier**, puis lance les commandes dans l'ordre.

1. **Installer le paquet.**
   ```sh
   sudo pacman -U centre-controle-2.1.0-1-x86_64.pkg.tar.zst
   ```
   pacman installe :
   - le programme dans `/usr/bin` ;
   - l'icône, l'entrée du menu et le démarrage automatique à l'ouverture de session ;
   - les règles système (udev, hwdb, tmpfiles) et le groupe `power` ;
   - la licence, le NOTICE et la documentation (`/usr/share/doc/centre-controle`).

2. **Te donner le droit de changer les modes sans mot de passe** (à faire une seule fois) :
   ```sh
   sudo usermod -aG power $USER
   ```
   Ferme ensuite ta session et rouvre-la. La commande `groups` doit afficher `power`.

3. **Si tu avais installé le Centre de contrôle avant avec `installer.sh`**, deux choses à retirer.
   - Les anciennes règles copiées dans /etc : elles passeraient devant celles du paquet.
     ```sh
     sudo rm -f /etc/udev/rules.d/72-ia-ventilation.rules /etc/udev/hwdb.d/72-ia-touche-g.hwdb /etc/tmpfiles.d/ia-ventilation.conf
     sudo systemd-hwdb update && sudo udevadm control --reload && sudo udevadm trigger
     ```
   - L'ancienne copie dans ton dossier personnel, pour ne pas avoir deux icônes dans le menu (sans sudo) :
     ```sh
     ../../installer.sh --desinstaller
     centre-controle --cache &
     ```

## Vérifier

```sh
pacman -Q centre-controle      # version installée
centre-controle materiel       # ce que l'application a trouvé sur le PC
centre-controle etat           # températures, ventilateurs, mode actuel
```

## Mettre à jour

Après une modification du code (dans le dépôt git) :

```sh
./fabriquer.sh
sudo pacman -U centre-controle-*.pkg.tar.zst
```

Pense à augmenter `pkgver` dans `PKGBUILD` (et `version` dans `../../Cargo.toml`) pour une nouvelle version, ou `pkgrel` pour une simple correction du paquet.

## Désinstaller

```sh
sudo pacman -R centre-controle
```

Tes réglages restent dans `~/.config/centre-controle/` : supprime ce dossier si tu n'en veux plus. Le groupe `power` reste aussi : `sudo gpasswd -d $USER power` pour en sortir.

## Dépannage

- **Un mode est grisé** : tu n'es pas encore dans le groupe `power`, ou tu n'as pas rouvert ta session.
- **Deux « Centre de contrôle » dans le menu** : l'ancienne installation personnelle est encore là (voir l'étape 3).
- **Le paquet ne se fabrique pas** : il faut `rust`, `pkgconf` et `base-devel` (`sudo pacman -S --needed rust pkgconf base-devel`).
