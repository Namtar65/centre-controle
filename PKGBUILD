# SPDX-License-Identifier: Apache-2.0
# Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
#
# Paquet Arch / Manjaro / EndeavourOS du Centre de contrôle.
#   ./fabriquer.sh            (prépare les sources depuis le dépôt, puis makepkg)
#   sudo pacman -U centre-controle-*.pkg.tar.zst
pkgname=centre-controle
pkgver=2.1.0
pkgrel=1
pkgdesc="Ventilation, modes d'énergie et clavier rétroéclairé pour PC portables (code écrit par une IA, Claude)"
arch=('x86_64')
license=('Apache-2.0')
depends=('gtk4' 'libadwaita' 'dbus' 'systemd')
makedepends=('rust' 'cargo' 'pkgconf')
optdepends=(
    'power-profiles-daemon: garde le bureau d’accord avec le mode choisi'
    'nvidia-utils: puissance et température des cartes NVIDIA'
    'bluez-utils: touche Bluetooth (Fn+F1)'
    'dmidecode: marque de la mémoire (sudo centre-controle memoire)'
)
install=centre-controle.install
source=("$pkgname-$pkgver.tar.gz")
sha256sums=('SKIP')
options=('!lto')

build() {
    cd "$pkgname-$pkgver/rust-panneau-de-controle"
    export CARGO_TARGET_DIR=target
    cargo build --release --locked
}

package() {
    cd "$pkgname-$pkgver/rust-panneau-de-controle"
    local id=fr.ialocale.CentreControle
    install -Dm755 target/release/centre-controle "$pkgdir/usr/bin/centre-controle"

    install -Dm644 "donnees/$id.svg" "$pkgdir/usr/share/icons/hicolor/scalable/apps/$id.svg"
    for z in 48 128 256; do
        install -Dm644 "donnees/$id-$z.png" "$pkgdir/usr/share/icons/hicolor/${z}x${z}/apps/$id.png"
    done

    install -Dm644 /dev/stdin "$pkgdir/usr/share/applications/centre-controle.desktop" <<FIN
[Desktop Entry]
Type=Application
Name=Centre de contrôle
GenericName=Ventilation et clavier
Comment=Modes d'énergie, ventilateurs, turbo et éclairage du clavier
Exec=centre-controle
Icon=$id
Terminal=false
Categories=Settings;HardwareSettings;System;
Keywords=ventilateur;température;G-mode;clavier;awcc;fan;thermal;profile;
StartupWMClass=$id
Actions=basculer-g;

[Desktop Action basculer-g]
Name=Basculer le G-mode
Exec=centre-controle basculer-g
FIN
    install -Dm644 /dev/stdin "$pkgdir/etc/xdg/autostart/centre-controle.desktop" <<FIN
[Desktop Entry]
Type=Application
Name=Centre de contrôle
Comment=Icône des températures près de l'horloge
Exec=centre-controle --cache
Icon=$id
Terminal=false
X-KDE-autostart-after=panel
FIN

    # droits sans programme root : groupe « power », udev, hwdb, tmpfiles
    install -Dm644 /dev/stdin "$pkgdir/usr/lib/sysusers.d/centre-controle.conf" <<FIN
g power - -
FIN
    install -Dm644 systeme/72-ia-ventilation.rules "$pkgdir/usr/lib/udev/rules.d/72-ia-ventilation.rules"
    install -Dm644 systeme/72-ia-touche-g.hwdb "$pkgdir/usr/lib/udev/hwdb.d/72-ia-touche-g.hwdb"
    install -Dm644 systeme/ia-ventilation.conf "$pkgdir/usr/lib/tmpfiles.d/ia-ventilation.conf"

    install -Dm644 ../LICENCE "$pkgdir/usr/share/licenses/$pkgname/LICENCE"
    install -Dm644 ../NOTICE "$pkgdir/usr/share/licenses/$pkgname/NOTICE"
    for f in README.md DOCUMENTATION.md INTEGRER.md CONTRIBUER.md WINDOWS.md; do
        install -Dm644 "$f" "$pkgdir/usr/share/doc/$pkgname/$f"
    done
}
