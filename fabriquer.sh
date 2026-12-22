#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
# Fabrique le paquet Arch à partir du dépôt git (sans sudo).
set -e
ICI=$(cd "$(dirname "$0")" && pwd)
VERSION=$(sed -n 's/^pkgver=//p' "$ICI/PKGBUILD")
cd "$ICI"
git -C "$ICI/../../.." archive --format=tar.gz --prefix="centre-controle-$VERSION/" -o "$ICI/centre-controle-$VERSION.tar.gz" HEAD
makepkg -f --cleanbuild
ls -1 "$ICI"/centre-controle-*.pkg.tar.zst
