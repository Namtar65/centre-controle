# Documentation du Centre de contrôle

## Démarrage

- **Au lancement de la session**, le Centre de contrôle démarre tout seul, réduit, avec son icône près de l'horloge. C'est le fichier `~/.config/autostart/centre-controle.desktop`, créé par `installer.sh`, qui s'en charge.
- **L'icône** affiche la température du processeur sur une pastille : verte en dessous de 80 °C, jaune à partir de 80 °C, rouge à partir de 90 °C.
  - Un clic ouvre la fenêtre, ou la cache si elle est déjà ouverte.
  - Un clic droit donne le menu des modes et « Quitter ».
- **Fermer la fenêtre** la cache seulement : l'icône reste près de l'horloge.
- **Relancer le programme** depuis le menu des applications montre la fenêtre déjà ouverte au lieu d'en ouvrir une deuxième.

## Onglet Ventilation

L'application n'affiche que ce que **ta machine** propose : un mode, une carte ou un réglage absent n'apparaît pas.

| Mode | Ce qu'il fait | Valeur du noyau (`platform_profile`) | power-profiles-daemon |
|---|---|---|---|
| Silencieux | Ventilateurs au plus bas, moins de puissance | `quiet` ou `low-power` | `power-saver` |
| Équilibré | Le réglage par défaut | `balanced` | `balanced` |
| Performance | Plus de puissance, sans ventilateurs à fond | `balanced-performance` | — |
| Performance max (« G-mode » sur Dell/Alienware) | Puissance maximale, ventilateurs à fond | `performance` | `performance` |
| Frais | Garde le châssis froid (mode « Cool » du constructeur) | `cool` | — |
| Manuel (boost) | Tu règles toi-même le boost de chaque ventilateur | `custom` + `fan*_boost` (alienware-wmi) | — |

Quand power-profiles-daemon (ou tuned-ppd) est installé, les modes qui ont un équivalent passent par lui : l'icône batterie du bureau reste d'accord. Les autres modes sont écrits directement dans `/sys/class/platform-profile/*/profile` (ou `/sys/firmware/acpi/platform_profile` sur les noyaux avant 6.14).

L'onglet affiche aussi :
- la température du processeur (Intel, AMD, ARM) et de la carte graphique, avec leurs noms lus sur la machine ;
- la vitesse des ventilateurs ;
- la puissance de la carte graphique (NVIDIA par `nvidia-smi`, AMD/Intel par leur pilote). Elle n'est lue que si la carte est déjà réveillée : l'application ne la réveille jamais ;
- les **autres capteurs** trouvés : sondes du constructeur sous leur nom d'origine, SSD, barrettes de mémoire, batterie.

Le bouton **Turbo** active ou coupe le turbo du processeur (`intel_pstate/no_turbo` sur Intel, `cpufreq/boost` sur AMD).

Si un autre outil change le mode en douce (AWCC, asusctl, LenovoLegionLinux…), un bandeau d'alerte s'affiche en haut de la fenêtre.

## Onglet Clavier

Il n'apparaît que si un clavier Alienware AW-ELC (187c:0551) est présent.


- **Effets** : statique, respiration, fondu entre deux couleurs ou éteint. On règle aussi la vitesse et la luminosité.
- **Pas d'OpenRGB** : l'effet est enregistré dans le contrôleur du clavier lui-même (AW-ELC, 187c:0551). Il reste donc après un redémarrage, sans aucun programme lancé.
- **Batterie et veille** : sur batterie, la couleur est moitié moins forte ; en veille, le clavier s'éteint.
- **Raccourcis** : la partie droite de l'onglet permet de changer ou d'effacer les raccourcis globaux de chaque action (KDE Plasma seulement).

## Touches Fn du Dell G16 7630

Cette partie est propre au modèle d'origine. La touche G n'est écoutée que sur un PC Dell ou Alienware. Pour un autre modèle Dell, copie la ligne `evdev:atkbd:dmi:…` de `systeme/72-ia-touche-g.hwdb` en remplaçant `pnDellG167630` par ton modèle (`cat /sys/class/dmi/id/product_name`, sans espaces), après avoir vérifié le code de la touche avec `sudo evtest`.


| Touche | Action | Comment c'est branché |
|---|---|---|
| Fn + F1 (Bluetooth) | Allume ou éteint le Bluetooth | Le clavier envoie Méta+K, et un raccourci KDE lance `centre-controle bluetooth` |
| Fn + F7 | Luminosité du clavier : 100 %, puis 50 %, puis éteint | Le clavier envoie F18, et un raccourci KDE lance `centre-controle luminosite-suivante` |
| Fn + F9 (G) | Bascule entre G-mode et le mode d'avant | Lue directement par le Centre de contrôle (voir plus bas) |
| F2 à F6 (A à E) | Libres (touches macro pour les jeux) | Chacune envoie son propre code |

Pourquoi la touche G est lue directement : elle envoie deux choses en même temps, un F9 normal et le code G. Comme KDE reçoit les deux d'un coup, il ignore le raccourci. Le fichier `72-ia-touche-g.hwdb` transforme le code G en F17, et le Centre de contrôle le lit sur le clavier interne « AT Translated Set 2 ». Ce clavier ne transmet que les touches spéciales : la frappe normale passe par un autre périphérique.

## Ligne de commande

Le même programme sert aussi en ligne de commande. Ces commandes n'ouvrent pas de fenêtre et répondent tout de suite :

```sh
centre-controle etat                     # état complet
centre-controle etat --json              # le même état, en JSON (pour un autre programme)
centre-controle materiel                 # ce qui a été détecté sur ce PC (JSON)
centre-controle mode equilibre           # silencieux | equilibre | performance | gmode | frais | manuel
centre-controle basculer-g               # G-mode ↔ mode d'avant, avec notification
centre-controle boost 40 60              # boost des ventilateurs en % (passe en mode Manuel)
centre-controle turbo off                # on | off
centre-controle clavier statique 26a269  # statique | respiration | fondu | eteint
centre-controle clavier fondu 26a269 3584e4
centre-controle luminosite 50
centre-controle luminosite-suivante      # 100 % → 50 % → éteint
centre-controle bluetooth
centre-controle --cache                  # démarre réduit près de l'horloge
sudo ~/.local/bin/centre-controle memoire  # relève une fois la marque et la taille des barrettes de mémoire
```

## Droits (sans programme root permanent)

| Fichier | Rôle |
|---|---|
| `systeme/72-ia-ventilation.rules` | Donne au groupe `power` l'écriture sur les profils d'énergie (toutes marques) et sur le boost (alienware-wmi). Donne à l'utilisateur connecté l'accès au contrôleur du clavier AW-ELC et, sur Dell/Alienware, au clavier interne (touche G). |
| `systeme/72-ia-touche-g.hwdb` | Transforme le code de la touche G en F17 (Dell G16 7630 seulement) |
| `systeme/ia-ventilation.conf` | Donne au groupe `power` l'écriture sur le turbo (Intel ou AMD) et sur l'ancien fichier `platform_profile` |

## Réglages enregistrés

- **`ventilation.json`** : thème choisi, mode d'avant le G-mode, identifiant de la notification de la touche G, nom de la carte graphique.
- **`memoire.json`** : marque et taille des barrettes, relevées par `sudo centre-controle memoire`.
- **`clavier.json`** : dernier effet, couleurs, vitesse et luminosité du clavier.

Ces fichiers se trouvent dans `~/.config/centre-controle/` (ou le dossier donné par la variable `CENTRE_CONTROLE_CONFIG`).

## Dépannage

- **Pour savoir ce que l'application a trouvé** : `centre-controle materiel`.
- **Aucun mode n'apparaît** : ton noyau n'expose pas de `platform_profile` pour ce PC, et power-profiles-daemon n'est pas installé.

- **Un mode est grisé** : la règle udev n'est pas installée, ou l'utilisateur n'est pas dans le groupe `power`. Vérifie avec la commande `groups`.
- **La touche G ne fait rien** : vérifie que le Centre de contrôle tourne (son icône est près de l'horloge) et que `udevadm info /dev/input/event2 | grep KEY_68` affiche `f17`.
- **Les couleurs du clavier changent toutes seules** : un autre outil d'éclairage, comme OpenRGB, se lance au démarrage. Retire-le du démarrage automatique.
- **La carte graphique est limitée à 25 W** : AWCC tourne encore, ou bien nvidia-powerd (Dynamic Boost) est arrêté. Vérifie avec `systemctl status nvidia-powerd`.
