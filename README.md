# Centre de contrôle — version Rust (rust-panneau-de-controle)

Ce dossier contient l'application actuelle. La présentation complète et l'installation pour chaque distribution sont dans le [README du dépôt](../README.md).

> Code écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia, pas à la main. Projet non maintenu, forks bienvenus. Voir [NOTICE](../NOTICE).

## Installer

```sh
./installer.sh                 # compile si besoin, installe pour l'utilisateur, affiche les commandes sudo à lancer une fois
./installer.sh --desinstaller  # retire tout
./paquet.sh                    # fabrique dist/centre-controle-<version>-x86_64.tar.gz (installable sans Rust)
```

Dans une archive fabriquée par `paquet.sh`, le programme est déjà compilé : `./installer.sh` suffit.

## Organisation

| Chemin | Rôle |
|---|---|
| `noyau/` | **Le cœur, sans interface** (bibliothèque `centre-controle-noyau`) : détection du matériel, capteurs, modes, ventilateurs, turbo, clavier AW-ELC. Réutilisable dans une autre suite : voir [INTEGRER.md](INTEGRER.md). |
| `noyau/src/lib.rs` | Le trait `Plateforme` (ce qu'une interface demande au matériel) et son implémentation `Linux` |
| `noyau/src/materiel.rs` | Détection : processeur, cartes graphiques, ventilateurs, turbo, capteurs annexes, mémoire |
| `noyau/src/systeme.rs` | État complet, modes d'énergie (platform_profile, power-profiles-daemon), réglages |
| `noyau/src/clavier.rs` | Pilote HID du clavier rétroéclairé Alienware AW-ELC |
| `noyau/src/windows.rs` | Emplacement prévu pour Windows (vide) : voir [WINDOWS.md](WINDOWS.md) |
| `appli/` | **L'application GTK 4 / libadwaita** (programme `centre-controle`) : fenêtre, icône près de l'horloge, touche G, raccourcis KDE, ligne de commande |
| `appli/src/a_propos.rs` | Fenêtre « À propos » : le seul fichier à modifier pour personnaliser un fork |
| `systeme/` | Règles udev, hwdb et tmpfiles : les droits, sans programme root |
| `donnees/` | Icône |
| `captures/` | Captures d'écran |

## Documentation

- [DOCUMENTATION.md](DOCUMENTATION.md) : utilisation, ligne de commande, droits, dépannage
- [INTEGRER.md](INTEGRER.md) : intégrer le cœur dans un autre logiciel
- [CONTRIBUER.md](CONTRIBUER.md) : forker, ajouter une marque, règles des crédits
- [WINDOWS.md](WINDOWS.md) : pistes pour une version Windows
