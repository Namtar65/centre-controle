#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
#
# Installe le Centre de contrôle pour l'utilisateur courant (sans sudo), puis affiche
# les quelques commandes sudo à lancer une seule fois pour les règles système.
#
#   ./installer.sh              compile (si besoin) et installe
#   ./installer.sh --desinstaller
set -e
ICI=$(cd "$(dirname "$0")" && pwd)
BIN="$HOME/.local/bin"
APPLIS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICONES="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"
AUTO="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"
ID=fr.ialocale.CentreControle

# action : fichier .desktop, nom, arguments
ACTIONS="basculer-g-mode.desktop|Basculer le G-mode|basculer-g
cc-mode-silencieux.desktop|Passer en Silencieux|mode silencieux
cc-mode-equilibre.desktop|Passer en Équilibré|mode equilibre
cc-mode-performance.desktop|Passer en Performance|mode performance
cc-clavier-luminosite.desktop|Luminosité du clavier (100 / 50 / éteint)|luminosite-suivante
cc-bluetooth.desktop|Bluetooth allumé / éteint (Fn + F1)|bluetooth"

if [ "$1" = "--desinstaller" ]; then
    pkill -x centre-controle 2>/dev/null || true
    rm -f "$BIN/centre-controle" "$APPLIS/centre-controle.desktop" "$AUTO/centre-controle.desktop"
    echo "$ACTIONS" | while IFS='|' read -r f _ _; do rm -f "$APPLIS/$f"; done
    rm -f "$ICONES"/*/apps/$ID.png "$ICONES/scalable/apps/$ID.svg"
    echo "Centre de contrôle retiré (les règles système dans /etc restent : voir DOCUMENTATION.md)."
    exit 0
fi

# 1. le programme : binaire fourni avec l'archive, sinon compilation
if [ -x "$ICI/centre-controle" ]; then
    PROG="$ICI/centre-controle"
else
    command -v cargo >/dev/null || { echo "Il faut Rust pour compiler : voir README.md (rustup.rs, ou le paquet « rust »/« cargo » de ta distribution)."; exit 1; }
    echo "Compilation (une à deux minutes la première fois)…"
    (cd "$ICI" && cargo build --release --quiet)
    PROG="$ICI/target/release/centre-controle"
fi
mkdir -p "$BIN" "$APPLIS" "$AUTO" "$ICONES/scalable/apps"
pkill -x centre-controle 2>/dev/null || true
install -m 755 "$PROG" "$BIN/centre-controle"

# 2. icône
install -m 644 "$ICI/donnees/$ID.svg" "$ICONES/scalable/apps/$ID.svg"
for z in 48 128 256; do
    mkdir -p "$ICONES/${z}x${z}/apps"
    install -m 644 "$ICI/donnees/$ID-$z.png" "$ICONES/${z}x${z}/apps/$ID.png"
done
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -f -t "$ICONES" >/dev/null 2>&1 || true

# 3. menu des applications, démarrage de session, actions des raccourcis
cat > "$APPLIS/centre-controle.desktop" <<FIN
[Desktop Entry]
Type=Application
Name=Centre de contrôle
GenericName=Ventilation et clavier
Comment=Modes thermiques, ventilateurs, turbo et éclairage du clavier
Exec=$BIN/centre-controle
Icon=$ID
Terminal=false
Categories=Settings;HardwareSettings;System;
Keywords=ventilateur;température;G-mode;clavier;awcc;fan;thermal;profile;
StartupWMClass=$ID
Actions=basculer-g;

[Desktop Action basculer-g]
Name=Basculer le G-mode
Exec=$BIN/centre-controle basculer-g
FIN
cat > "$AUTO/centre-controle.desktop" <<FIN
[Desktop Entry]
Type=Application
Name=Centre de contrôle
Comment=Icône des températures près de l'horloge
Exec=$BIN/centre-controle --cache
Icon=$ID
Terminal=false
X-KDE-autostart-after=panel
FIN
echo "$ACTIONS" | while IFS='|' read -r f nom args; do
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s %s\nIcon=%s\nTerminal=false\nNoDisplay=true\n' \
        "$nom" "$BIN/centre-controle" "$args" "$ID" > "$APPLIS/$f"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$APPLIS" >/dev/null 2>&1 || true

# 4. lancement
setsid -f "$BIN/centre-controle" --cache >/dev/null 2>&1 || true

echo "Centre de contrôle installé dans $BIN (icône près de l'horloge, et dans le menu des applications)."
if ! id -nG | grep -qw power; then
    cat <<FIN

Règles système à installer une seule fois (elles donnent les droits sans programme root) :

  sudo groupadd -f power && sudo usermod -aG power $USER
  sudo cp "$ICI/systeme/72-ia-ventilation.rules" /etc/udev/rules.d/
  sudo cp "$ICI/systeme/72-ia-touche-g.hwdb" /etc/udev/hwdb.d/      # utile seulement sur Dell G16 7630 (touche G)
  sudo cp "$ICI/systeme/ia-ventilation.conf" /etc/tmpfiles.d/
  sudo systemd-hwdb update && sudo udevadm control --reload && sudo udevadm trigger
  sudo systemd-tmpfiles --create /etc/tmpfiles.d/ia-ventilation.conf

Puis ferme et rouvre ta session (pour le groupe « power »).
FIN
fi
