// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Contrôleur d'éclairage du clavier (USB « AW-ELC », 187c:0551), piloté directement par /dev/hidrawN.
//! Paquets de 33 octets ; les effets sont enregistrés dans le contrôleur et restent après un redémarrage.
//! Réécriture en Rust de programmes/clavier-elc.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::PathBuf;

use serde_json::Value;

use crate::systeme;

const ZONES: [u8; 4] = [0, 1, 2, 3]; // 3 zones de clavier + le pavé numérique

const REQUETE: u8 = 0x20;
const ANIM_UTILISATEUR: u8 = 0x21;
const ANIM_ALIM: u8 = 0x22;
const DEBUT_SERIE: u8 = 0x23;
const AJOUT_ACTION: u8 = 0x24;
const ATTENUATION: u8 = 0x26;
const COULEUR: u8 = 0x27;

const NOUVELLE: u8 = 0x01;
const FIN_ENREGISTRER: u8 = 0x02;
const SUPPRIMER: u8 = 0x04;
const PAR_DEFAUT: u8 = 0x06;

const EFFET_COULEUR: u8 = 0x00;
const EFFET_FONDU: u8 = 0x02;

const SECTEUR_VEILLE: u16 = 0x5B;
const SECTEUR_CHARGE: u16 = 0x5C;
const SECTEUR_EN_CHARGE: u16 = 0x5D;
const BATTERIE_VEILLE: u16 = 0x5E;
const BATTERIE: u16 = 0x5F;
const BATTERIE_FAIBLE: u16 = 0x60;

pub const MEMO: &str = "clavier.json";

pub type Rvb = (u8, u8, u8);

pub fn peripherique() -> Option<PathBuf> {
    let mut liste: Vec<_> = fs::read_dir("/sys/class/hidraw").ok()?.flatten().collect();
    liste.sort_by_key(|d| d.file_name());
    liste.into_iter().find_map(|h| {
        let u = fs::read_to_string(h.path().join("device/uevent")).ok()?.to_uppercase();
        u.contains("0000187C:00000551").then(|| PathBuf::from("/dev").join(h.file_name()))
    })
}

pub fn accessible() -> bool {
    peripherique().is_some_and(systeme::ecrivable)
}

struct Controleur(File);

impl Controleur {
    fn ouvrir() -> Result<Self, String> {
        let dev = peripherique().ok_or("Contrôleur du clavier introuvable.")?;
        OpenOptions::new().read(true).write(true).open(&dev).map(Controleur).map_err(|_| {
            format!("Pas le droit d'écrire sur {} : installe la règle udev du Centre de contrôle.", dev.display())
        })
    }

    fn envoyer(&mut self, octets: &[u8]) -> Result<[u8; 33], String> {
        if octets.len() > 32 {
            return Err("paquet trop long".into());
        }
        let mut paquet = [0u8; 34]; // 0x00 = numéro de rapport, puis 0x03 + commande
        paquet[1] = 0x03;
        paquet[2..2 + octets.len()].copy_from_slice(octets);
        self.0.write_all(&paquet).map_err(|e| e.to_string())?;
        let mut reponse = [0u8; 34];
        // HIDIOCGINPUT(34)
        let req = (3u64 << 30) | ((reponse.len() as u64) << 16) | ((b'H' as u64) << 8) | 0x0A;
        let r = unsafe { libc::ioctl(self.0.as_raw_fd(), req as _, reponse.as_mut_ptr()) };
        if r < 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut out = [0u8; 33];
        out.copy_from_slice(&reponse[1..]);
        Ok(out)
    }

    fn version(&mut self) -> Result<String, String> {
        let r = self.envoyer(&[REQUETE, 0x00])?;
        Ok(format!("{}.{}.{}", r[3], r[4], r[5]))
    }

    fn avec_zones(debut: &[u8]) -> Vec<u8> {
        let mut v = debut.to_vec();
        v.push(ZONES.len() as u8);
        v.extend_from_slice(&ZONES);
        v
    }

    fn couleur(&mut self, (r, v, b): Rvb) -> Result<(), String> {
        self.envoyer(&Self::avec_zones(&[COULEUR, r, v, b, 0])).map(|_| ())
    }

    /// 0 = pleine luminosité, 100 = éteint
    fn attenuation(&mut self, pourcent: u8) -> Result<(), String> {
        self.envoyer(&Self::avec_zones(&[ATTENUATION, pourcent.min(100), 0])).map(|_| ())
    }

    fn anim(&mut self, sous: u8, ident: u16) -> Result<(), String> {
        let cmd = if (SECTEUR_VEILLE..=BATTERIE_FAIBLE).contains(&ident) { ANIM_ALIM } else { ANIM_UTILISATEUR };
        self.envoyer(&[cmd, 0, sous, (ident >> 8) as u8, (ident & 0xFF) as u8]).map(|_| ())
    }

    /// actions : (effet, durée ms, tempo, couleur)
    fn enregistrer(&mut self, ident: u16, actions: &[(u8, u16, u16, Rvb)]) -> Result<(), String> {
        self.anim(SUPPRIMER, ident)?;
        self.anim(NOUVELLE, ident)?;
        self.envoyer(&Self::avec_zones(&[DEBUT_SERIE, 1, 0]))?;
        for groupe in actions.chunks(3) {
            let mut o = vec![AJOUT_ACTION];
            for &(effet, duree, tempo, (r, v, b)) in groupe {
                o.extend_from_slice(&[effet, (duree >> 8) as u8, duree as u8, (tempo >> 8) as u8, tempo as u8, r, v, b]);
            }
            self.envoyer(&o)?;
        }
        self.anim(FIN_ENREGISTRER, ident)?;
        self.anim(PAR_DEFAUT, ident)
    }
}

pub fn hexa(c: &str) -> Result<Rvb, String> {
    let c = c.trim_start_matches('#');
    let n = |i: usize| u8::from_str_radix(c.get(i..i + 2).unwrap_or("zz"), 16);
    match (c.len(), n(0), n(2), n(4)) {
        (6, Ok(r), Ok(v), Ok(b)) => Ok((r, v, b)),
        _ => Err(format!("couleur invalide : {c}")),
    }
}

/// Effets proposés : (nom affiché, code, nombre de couleurs)
pub const EFFETS: [(&str, &str, u8); 4] = [
    ("Statique", "statique", 1),
    ("Respiration", "respiration", 1),
    ("Fondu entre deux couleurs", "fondu", 2),
    ("Éteint", "eteint", 0),
];

fn actions_effet(effet: &str, c1: Rvb, c2: Rvb, vitesse: u8) -> Result<Vec<(u8, u16, u16, Rvb)>, String> {
    let duree = (4000 - 35 * vitesse.min(100) as u32) as u16; // 4 s à 0,5 s
    let noir = (0, 0, 0);
    Ok(match effet {
        "statique" => vec![(EFFET_COULEUR, 0xFFFF, 1, c1)],
        "respiration" => vec![(EFFET_FONDU, duree, 0x40, c1), (EFFET_FONDU, duree, 0x40, noir)],
        "fondu" => vec![(EFFET_FONDU, duree, 0x40, c1), (EFFET_FONDU, duree, 0x40, c2)],
        "eteint" => vec![(EFFET_COULEUR, 0xFFFF, 1, noir)],
        _ => return Err(format!("effet inconnu : {effet}")),
    })
}

/// Enregistre l'effet dans le contrôleur (secteur et batterie, à moitié sur batterie) et l'affiche tout de suite.
pub fn appliquer(effet: &str, couleur1: &str, couleur2: &str, vitesse: u8) -> Result<String, String> {
    let (c1, c2) = (hexa(couleur1)?, hexa(couleur2)?);
    let act = actions_effet(effet, c1, c2, vitesse)?;
    let demi: Vec<_> = act.iter().map(|&(e, d, t, (r, v, b))| (e, d, t, (r / 2, v / 2, b / 2))).collect();
    let mut k = Controleur::ouvrir()?;
    for ident in [SECTEUR_CHARGE, SECTEUR_EN_CHARGE] {
        k.enregistrer(ident, &act)?;
    }
    k.enregistrer(BATTERIE, &demi)?;
    for ident in [SECTEUR_VEILLE, BATTERIE_VEILLE] {
        k.enregistrer(ident, &[(EFFET_COULEUR, 0xFFFF, 1, (0, 0, 0))])?; // éteint pendant la mise en veille
    }
    if effet == "statique" || effet == "eteint" {
        k.couleur(act[0].3)?;
    }
    systeme::memo_maj(MEMO, "effet", Value::from(effet));
    systeme::memo_maj(MEMO, "couleur1", Value::from(couleur1.trim_start_matches('#')));
    systeme::memo_maj(MEMO, "couleur2", Value::from(couleur2.trim_start_matches('#')));
    systeme::memo_maj(MEMO, "vitesse", Value::from(vitesse));
    let nom = match effet {
        "statique" => "Couleur fixe",
        "respiration" => "Respiration",
        "fondu" => "Fondu",
        _ => "Rétroéclairage coupé",
    };
    Ok(format!("{nom} enregistré dans le clavier."))
}

pub fn luminosite(pourcent: u8) -> Result<String, String> {
    let p = pourcent.min(100);
    Controleur::ouvrir()?.attenuation(100 - p)?;
    systeme::memo_maj(MEMO, "luminosite", Value::from(p));
    Ok(format!("Luminosité du clavier : {p} %."))
}

/// Touche Fn+F7 : 100 % → 50 % → éteint → 100 %.
pub fn luminosite_suivante() -> Result<String, String> {
    let actuelle = systeme::memo_fichier(MEMO).get("luminosite").and_then(|v| v.as_u64()).unwrap_or(100);
    luminosite(match actuelle {
        100 => 50,
        50 => 0,
        _ => 100,
    })
}

pub fn version() -> Option<String> {
    Controleur::ouvrir().ok()?.version().ok()
}
