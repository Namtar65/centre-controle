// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Raccourcis globaux de KDE (kglobalaccel, par D-Bus). Chaque action est un fichier .desktop
//! que KDE lance quand on appuie sur la touche assignée. KDE code les touches comme Qt :
//! on traduit donc les touches GTK (keyval + modificateurs) en entiers Qt, et inversement.

use std::fs;
use std::path::PathBuf;

use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk::glib::translate::{FromGlib, IntoGlib};

fn cle(v: u32) -> gdk::Key {
    unsafe { gdk::Key::from_glib(v) }
}

pub struct Action {
    pub fichier: &'static str,
    pub nom: &'static str,
    /// arguments passés au Centre de contrôle (ou commande complète si elle commence par « ! »)
    pub commande: &'static str,
}

pub const ACTIONS: [Action; 7] = [
    Action { fichier: "basculer-g-mode.desktop", nom: "Basculer le G-mode", commande: "basculer-g" },
    Action { fichier: "centre-controle.desktop", nom: "Ouvrir le Centre de contrôle", commande: "" },
    Action { fichier: "cc-mode-silencieux.desktop", nom: "Passer en Silencieux", commande: "mode silencieux" },
    Action { fichier: "cc-mode-equilibre.desktop", nom: "Passer en Équilibré", commande: "mode equilibre" },
    Action { fichier: "cc-mode-performance.desktop", nom: "Passer en Performance", commande: "mode performance" },
    Action { fichier: "cc-clavier-luminosite.desktop", nom: "Luminosité du clavier (100 / 50 / éteint)", commande: "luminosite-suivante" },
    Action { fichier: "cc-bluetooth.desktop", nom: "Bluetooth allumé / éteint (Fn + F1)", commande: "bluetooth" },
];

fn applis() -> PathBuf {
    glib::user_data_dir().join("applications")
}

/// Crée les fichiers .desktop manquants (ceux qui existent déjà ne sont pas touchés).
pub fn assurer_fichiers() {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "centre-controle".into());
    let _ = fs::create_dir_all(applis());
    for a in &ACTIONS {
        let f = applis().join(a.fichier);
        if !f.exists() {
            let _ = fs::write(
                f,
                format!(
                    "[Desktop Entry]\nType=Application\nName={}\nExec={exe} {}\nIcon=preferences-system-power\nTerminal=false\nNoDisplay=true\n",
                    a.nom, a.commande
                ),
            );
        }
    }
}

fn kglobalaccel(methode: &str, args: glib::Variant, type_retour: Option<&str>) -> Option<glib::Variant> {
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    bus.call_sync(
        Some("org.kde.kglobalaccel"),
        "/kglobalaccel",
        "org.kde.KGlobalAccel",
        methode,
        Some(&args),
        type_retour.map(|t| glib::VariantTy::new(t).unwrap()),
        gio::DBusCallFlags::NONE,
        3000,
        gio::Cancellable::NONE,
    )
    .ok()
}

fn ident(a: &Action) -> Vec<String> {
    vec![a.fichier.into(), "_launch".into(), a.nom.into(), a.nom.into()]
}

/// Touches (codes Qt) assignées à une action.
pub fn lire(a: &Action) -> Vec<i32> {
    kglobalaccel("doRegister", (ident(a),).to_variant(), None);
    kglobalaccel("shortcut", (ident(a),).to_variant(), Some("(ai)"))
        .and_then(|r| r.child_value(0).get::<Vec<i32>>())
        .map(|v| v.into_iter().filter(|&c| c != 0).collect())
        .unwrap_or_default()
}

/// Remplace les touches d'une action (liste vide = effacer).
pub fn regler(a: &Action, touches: &[i32]) {
    kglobalaccel("doRegister", (ident(a),).to_variant(), None);
    let t: Vec<i32> = if touches.is_empty() { vec![0] } else { touches.to_vec() };
    kglobalaccel("setShortcut", (ident(a), t, 6u32).to_variant(), Some("(ai)"));
}

// ------------------------------------------------------------------ touches GTK ↔ codes Qt

const QT_SHIFT: i32 = 0x0200_0000;
const QT_CTRL: i32 = 0x0400_0000;
const QT_ALT: i32 = 0x0800_0000;
const QT_META: i32 = 0x1000_0000;

/// (keyval GDK, touche Qt) pour les touches qui ne sont pas des caractères
const TABLE: &[(u32, i32)] = &[
    (0xff1b, 0x0100_0000), // Échap
    (0xff09, 0x0100_0001), // Tab
    (0xff08, 0x0100_0003), // Retour arrière
    (0xff0d, 0x0100_0004), // Entrée
    (0xff8d, 0x0100_0005), // Entrée du pavé
    (0xff63, 0x0100_0006), // Inser
    (0xffff, 0x0100_0007), // Suppr
    (0xff13, 0x0100_0008), // Pause
    (0xff61, 0x0100_0009), // Impr. écran
    (0xff50, 0x0100_0010), // Début
    (0xff57, 0x0100_0011), // Fin
    (0xff51, 0x0100_0012), // Gauche
    (0xff52, 0x0100_0013), // Haut
    (0xff53, 0x0100_0014), // Droite
    (0xff54, 0x0100_0015), // Bas
    (0xff55, 0x0100_0016), // Page préc.
    (0xff56, 0x0100_0017), // Page suiv.
    (0xff14, 0x0100_0026), // Arrêt défil.
    (0x1008ff11, 0x0100_0070), // Volume -
    (0x1008ff12, 0x0100_0071), // Muet
    (0x1008ff13, 0x0100_0072), // Volume +
    (0x1008ff14, 0x0100_0080), // Lecture
    (0x1008ff15, 0x0100_0081), // Stop
    (0x1008ff16, 0x0100_0082), // Précédent
    (0x1008ff17, 0x0100_0083), // Suivant
    (0x1008ff19, 0x0100_00a0), // Courrier
    (0x1008ff32, 0x0100_00a1), // Média
    (0x1008ff8f, 0x0100_00fa), // Webcam
    (0x1008ff02, 0x0100_00f2), // Luminosité +
    (0x1008ff03, 0x0100_00f3), // Luminosité -
];

pub fn vers_qt(keyval: gdk::Key, mods: gdk::ModifierType) -> Option<i32> {
    let kv = keyval.to_lower();
    let k = kv.into_glib();
    let touche = if (0xffbe..=0xffe0).contains(&k) {
        0x0100_0030 + (k - 0xffbe) as i32 // F1 à F35
    } else if (0x1008ff40..=0x1008ff4f).contains(&k) {
        0x0100_00a2 + (k - 0x1008ff40) as i32 // XF86Launch0 à F → Qt Launch0 à F
    } else if let Some(&(_, q)) = TABLE.iter().find(|(g, _)| *g == k) {
        q
    } else if let Some(c) = kv.to_unicode().filter(|c| !c.is_control()) {
        c.to_uppercase().next().unwrap_or(c) as i32
    } else {
        return None;
    };
    let mut q = touche;
    if mods.contains(gdk::ModifierType::SHIFT_MASK) {
        q |= QT_SHIFT;
    }
    if mods.contains(gdk::ModifierType::CONTROL_MASK) {
        q |= QT_CTRL;
    }
    if mods.contains(gdk::ModifierType::ALT_MASK) {
        q |= QT_ALT;
    }
    if mods.contains(gdk::ModifierType::SUPER_MASK) || mods.contains(gdk::ModifierType::META_MASK) {
        q |= QT_META;
    }
    Some(q)
}

/// Texte lisible d'un code Qt, par exemple « Méta+Maj+G » ou « Lancer (9) ».
pub fn texte(code: i32) -> String {
    let touche = code & 0x01ff_ffff;
    let mut mods = gdk::ModifierType::empty();
    if code & QT_SHIFT != 0 {
        mods |= gdk::ModifierType::SHIFT_MASK;
    }
    if code & QT_CTRL != 0 {
        mods |= gdk::ModifierType::CONTROL_MASK;
    }
    if code & QT_ALT != 0 {
        mods |= gdk::ModifierType::ALT_MASK;
    }
    if code & QT_META != 0 {
        mods |= gdk::ModifierType::SUPER_MASK;
    }
    let keyval: u32 = if (0x0100_0030..=0x0100_0052).contains(&touche) {
        0xffbe + (touche - 0x0100_0030) as u32
    } else if (0x0100_00a2..=0x0100_00b1).contains(&touche) {
        // GTK n'a pas de joli nom pour ces touches : on écrit « Lancer (n) » comme KDE
        let n = touche - 0x0100_00a2;
        let mut t = gtk::accelerator_get_label(cle(0), mods).to_string();
        t.push_str(&format!("Lancer ({})", if n < 10 { n.to_string() } else { ((b'A' + (n - 10) as u8) as char).to_string() }));
        return t;
    } else if let Some(&(g, _)) = TABLE.iter().find(|(_, q)| *q == touche) {
        g
    } else if let Some(c) = char::from_u32(touche as u32) {
        gdk::unicode_to_keyval(c.to_lowercase().next().unwrap_or(c) as u32)
    } else {
        return format!("touche {code:#x}");
    };
    gtk::accelerator_get_label(cle(keyval), mods).to_string()
}

