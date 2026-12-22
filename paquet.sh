#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
# Fabrique une archive prête à installer sur un autre PC (sans Rust) : dist/centre-controle-<version>-x86_64.tar.gz
set -e
ICI=$(cd "$(dirname "$0")" && pwd)
cd "$ICI"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --quiet
NOM="centre-controle-$VERSION-x86_64"
rm -rf "dist/$NOM" && mkdir -p "dist/$NOM"
cp target/release/centre-controle installer.sh README.md DOCUMENTATION.md INTEGRER.md WINDOWS.md ../LICENCE ../NOTICE "dist/$NOM/"
cp -r donnees systeme "dist/$NOM/"
strip "dist/$NOM/centre-controle" 2>/dev/null || true
tar -C dist -czf "dist/$NOM.tar.gz" "$NOM"
echo "dist/$NOM.tar.gz"
