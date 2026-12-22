// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Touche G (Fn+F9), lue directement sur le clavier interne « AT Translated Set 2 ».
//! KDE l'ignore parce que le clavier envoie en même temps un F9 normal ; on l'écoute donc nous-mêmes
//! (accès donné par la règle udev 72-ia-ventilation.rules, uniquement sur ce périphérique).

use std::fs::{self, File};
use std::io::Read;
use std::time::{Duration, Instant};

/// prog3, F17, KEY_PERFORMANCE : selon le remap hwdb installé
const TOUCHES_G: [u16; 3] = [202, 187, 701];

fn trouver() -> Option<File> {
    let mut liste: Vec<_> = fs::read_dir("/sys/class/input").ok()?.flatten().collect();
    liste.sort_by_key(|d| d.file_name());
    liste.into_iter().find_map(|d| {
        let nom = d.file_name().to_string_lossy().to_string();
        if !nom.starts_with("event") {
            return None;
        }
        let n = fs::read_to_string(d.path().join("device/name")).ok()?;
        (n.trim() == "AT Translated Set 2 keyboard").then(|| File::open(format!("/dev/input/{nom}")).ok()).flatten()
    })
}

/// Lance un fil qui appelle `sur_appui` à chaque appui sur la touche G (un seul par demi-seconde).
pub fn ecouter(sur_appui: impl Fn() + Send + 'static) -> bool {
    // touche propre aux Dell / Alienware : ailleurs, ces codes peuvent servir à autre chose
    let marque = noyau::systeme::lire("/sys/class/dmi/id/sys_vendor");
    if !(marque.starts_with("Dell") || marque.starts_with("Alienware")) || noyau::systeme::mode("gmode").is_none() {
        return false;
    }
    let Some(mut f) = trouver() else { return false };
    std::thread::spawn(move || {
        const TAILLE: usize = 24; // struct input_event sur 64 bits
        let mut tampon = [0u8; TAILLE * 64];
        let mut dernier: Option<Instant> = None;
        while let Ok(n) = f.read(&mut tampon) {
            if n == 0 {
                break;
            }
            for ev in tampon[..n].chunks_exact(TAILLE) {
                let typ = u16::from_ne_bytes([ev[16], ev[17]]);
                let code = u16::from_ne_bytes([ev[18], ev[19]]);
                let val = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
                if typ == 1 && val == 1 && TOUCHES_G.contains(&code) {
                    if dernier.is_some_and(|d| d.elapsed() < Duration::from_millis(500)) {
                        continue; // rebond
                    }
                    dernier = Some(Instant::now());
                    sur_appui();
                }
            }
        }
    });
    true
}
