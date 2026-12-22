# Contribuer, forker, reprendre le projet

Le créateur du dépôt **ne maintient pas** ce logiciel : il est partagé tel quel. Si tu veux le faire vivre, **forke-le** : c'est fait pour.

## Les crédits : ce qui est obligatoire, ce qui est souhaité

- **Obligatoire** (licence Apache 2.0, section 4) : garder le fichier **[NOTICE](../NOTICE)**, qui dit que le code a été écrit par une intelligence artificielle (Claude, d'Anthropic). Garder aussi la phrase `MENTION_IA` de la fenêtre « À propos ».
- **Souhaité** : citer **Namtar helioskia**, à l'origine de l'idée.
- **Libre** : ajouter ton nom, ton site, ta façon d'empaqueter.

Chaque fichier de code commence par deux lignes :

```rust
// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
```

Si tu écris un fichier toi-même, mets ce qui est vrai (par exemple « Écrit par <toi> »), en gardant la ligne SPDX.

## Personnaliser « À propos »

Tout est dans **`appli/src/a_propos.rs`** : `MAINTENEUR`, `SITE`, `BOGUES`, `NOM`, `ICONE`. La version affichée vient de `version` dans `Cargo.toml` (section `[workspace.package]`) : change-la à chaque nouvelle version, l'application suit toute seule.

Pour renommer l'application (identifiant `fr.ialocale.CentreControle`), change aussi `ICONE`, l'identifiant dans `appli/src/main.rs`, les noms de fichiers de `donnees/` et la variable `ID` d'`installer.sh`.

## Ajouter le matériel d'une autre marque

Tout se passe dans `noyau/src/` :

| Pour… | Où | Comment |
|---|---|---|
| Les ventilateurs d'un pilote | `materiel.rs`, `PILOTES_VENTILATEURS` | Ajoute le nom du pilote hwmon (`cat /sys/class/hwmon/hwmon*/name`) |
| Les sondes nommées d'un constructeur | `materiel.rs`, `PILOTES_SONDES` | Ajoute le nom du pilote hwmon ; ses libellés `temp*_label` seront affichés |
| Un nom de sonde peu clair (« Video » → « GPU ») | `materiel.rs`, `LIBELLES_SONDES` | Ajoute la paire (nom brut, nom affiché) ; un nom absent s'affiche tel quel |
| Une marque de mémoire affichée en code (« 859B… ») | `materiel.rs`, `FABRICANTS_MEMOIRE` | Ajoute le code JEDEC (4 caractères) et le nom ; un code inconnu s'affiche tel quel |
| La température d'un processeur | `materiel.rs`, `temp_cpu` | Ajoute le pilote et le libellé de la sonde principale |
| Un mode d'énergie | `systeme.rs`, `CATALOGUE` | Ajoute la valeur `platform_profile` dans `valeurs` du mode qui lui correspond |
| Un réglage propre à une marque (boost, courbe…) | `systeme.rs` | Suis l'exemple de `regler_boost` (alienware-wmi), puis ajoute la règle udev dans `systeme/72-ia-ventilation.rules` |
| Un autre clavier rétroéclairé | nouveau module à côté de `clavier.rs` | Le module actuel ne parle qu'au contrôleur Alienware AW-ELC (187c:0551) |
| Un autre système (Windows…) | `lib.rs` + nouveau module | Implémente le trait `Plateforme` : voir [WINDOWS.md](WINDOWS.md) |

Principes à garder :

1. **Rien en dur pour un modèle** : on découvre ce que la machine expose, et ce qui manque n'est pas affiché.
2. **Pas de programme root permanent** : les droits passent par des règles udev/tmpfiles installées une fois.
3. **Ne jamais réveiller la carte graphique** pour la lire.
4. **L'interface ne se fige jamais** : les lectures se font hors du fil de GTK.

## Compiler et vérifier

```sh
cargo build --release
./target/release/centre-controle materiel     # ce que ta machine expose
./target/release/centre-controle etat
```

Pour voir la fenêtre sans l'installer : `./target/release/centre-controle`.

## Empaqueter

`./paquet.sh` fabrique une archive à installer avec `installer.sh`. Pour un vrai paquet (AUR, .deb, .rpm, Flatpak), installe le programme dans `/usr/bin`, l'icône dans `/usr/share/icons/hicolor`, le `.desktop` dans `/usr/share/applications` et les fichiers de `systeme/` dans `/usr/lib/udev/rules.d`, `/usr/lib/udev/hwdb.d` et `/usr/lib/tmpfiles.d`. Le groupe `power` doit exister. Un Flatpak n'aura pas accès à /sys en écriture : il faudrait un petit service hôte.
