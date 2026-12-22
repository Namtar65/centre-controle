# Intégrer le Centre de contrôle dans un autre logiciel

Le projet est coupé en deux :

- **`noyau/`** (bibliothèque Rust `centre-controle-noyau`) : tout ce qui touche au matériel, **sans interface graphique** ni dépendance à GTK ;
- **`appli/`** : l'application GTK, qui n'est qu'une façon parmi d'autres d'afficher le noyau.

Il y a trois façons de s'en servir ailleurs, de la plus simple à la plus intégrée.

## 1. Depuis n'importe quel langage : la ligne de commande en JSON

```sh
centre-controle materiel        # ce qui a été détecté (constructeur, modèle, processeur, cartes, modes, ventilateurs…)
centre-controle etat --json     # l'état complet à l'instant (températures, ventilateurs, mode, carte graphique…)
centre-controle mode equilibre  # appliquer un mode (réponse en une phrase)
centre-controle boost 40 60
centre-controle turbo off
```

Exemple en Python :

```python
import json, subprocess
etat = json.loads(subprocess.run(["centre-controle", "etat", "--json"], capture_output=True, text=True).stdout)
print(etat["temp_cpu"], etat["mode"], [v["tours"] for v in etat["ventilateurs"]])
```

Exemple en shell : `centre-controle etat --json | jq .temp_cpu`

Principaux champs de `etat --json` :

| Champ | Sens |
|---|---|
| `temp_cpu` | Température du processeur (°C) ou `null` |
| `graphique` | `presente`, `nom`, `fabricant`, `eveillee`, `temp`, `conso` (W), `limite`, `defaut`, `max`, `pstate` |
| `ventilateurs` | Liste de `{id, nom, tours, max, boost}` (`boost` en %, `null` si non réglable) |
| `mode` | Mode actuel : `silencieux`, `equilibre`, `performance`, `gmode`, `frais`, `manuel` (ou vide) |
| `possibles` | Pour chaque mode de la machine : peut-il être appliqué sans mot de passe ? |
| `turbo_dispo`, `turbo`, `turbo_ecriture` | Turbo présent, actif, modifiable |
| `autres` | Autres capteurs : `[nom, °C]` |
| `conflits` | Alertes (autre outil qui reprend la main, carte graphique bridée…) |

## 2. Depuis un programme Rust : la bibliothèque

Dans le `Cargo.toml` de ton projet :

```toml
[dependencies]
centre-controle-noyau = { git = "<adresse du dépôt>" }
# ou, en local : { path = "chemin/vers/rust-panneau-de-controle/noyau" }
```

```rust
use centre_controle_noyau::{plateforme, Plateforme};

let p = plateforme();                 // Linux aujourd'hui ; Windows plus tard (voir WINDOWS.md)
let e = p.etat(false);                // false = lecture rapide (toutes les secondes) ; true = + vérifications lentes
println!("{:?} °C, mode {}", e.temp_cpu, e.mode);
for m in p.modes() {
    println!("{} → {}", m.id, m.nom);
}
println!("{}", p.regler_mode("silencieux"));
let tout = p.materiel();              // résumé, sérialisable en JSON (serde)
```

Le trait `Plateforme` (dans `noyau/src/lib.rs`) est le contrat entre le matériel et une interface : une suite qui l'utilise marchera avec toute future implémentation (Windows, autre marque…). Les modules `systeme`, `materiel` et `clavier` restent accessibles pour aller plus loin (capteurs annexes, clavier AW-ELC…).

Règles à respecter :

- **Lire dans un fil à part.** `etat()` lit /sys et peut lancer `nvidia-smi` : quelques dizaines de millisecondes. L'application GTK lit toutes les secondes dans un fil dédié (voir `appli/src/ui.rs`, `fil_capteurs`).
- **Ne jamais réveiller la carte graphique.** Le noyau ne lit la carte que si elle est déjà éveillée ; garde ce principe.
- **Droits.** Le noyau ne demande jamais de mot de passe : il écrit dans /sys si les règles de `systeme/` sont installées, sinon il le dit dans la phrase renvoyée.

## 3. Reprendre l'interface

`appli/` est une application GTK 4 / libadwaita classique. Pour l'insérer dans une autre suite GTK, la fenêtre se construit dans `Appli::construire` (`appli/src/ui.rs`) ; la colonne Ventilation et l'onglet Clavier sont des `gtk::Box` qu'on peut placer ailleurs. Pour une suite Qt ou web, le plus simple reste la ligne de commande JSON (méthode 1) ou une petite couche autour de la bibliothèque (méthode 2).

## Réglages enregistrés

Le noyau range ses mémos (nom de la carte graphique, mode d'avant le G-mode, clavier…) dans `~/.config/centre-controle/`. Une suite peut choisir un autre dossier avec la variable d'environnement `CENTRE_CONTROLE_CONFIG`.
