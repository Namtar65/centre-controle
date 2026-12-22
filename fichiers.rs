// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Petites fonctions de lecture/écriture de /sys et du dossier de réglages (« mémo »).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// Contenu d'un fichier, sans espaces autour ; chaîne vide s'il n'existe pas ou n'est pas lisible.
pub fn lire(p: impl AsRef<Path>) -> String {
    fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// Nombre lu dans un fichier (0 si absent).
pub fn lire_nb(p: impl AsRef<Path>) -> i64 {
    lire(p).parse().unwrap_or(0)
}

/// L'utilisateur courant peut-il écrire ce fichier ?
#[cfg(unix)]
pub fn ecrivable(p: impl AsRef<Path>) -> bool {
    let Ok(c) = std::ffi::CString::new(p.as_ref().as_os_str().as_encoded_bytes()) else { return false };
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

#[cfg(not(unix))]
pub fn ecrivable(p: impl AsRef<Path>) -> bool {
    fs::metadata(p).is_ok_and(|m| !m.permissions().readonly())
}

pub fn ecrire(p: impl AsRef<Path>, v: impl ToString) -> bool {
    fs::write(p, v.to_string()).is_ok()
}

/// Dossiers d'une classe de /sys (ex. « hwmon »), triés.
pub fn classe(nom: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(format!("/sys/class/{nom}"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Premier capteur hwmon portant ce nom de pilote (ex. « coretemp »).
pub fn hwmon(nom: &str) -> Option<PathBuf> {
    classe("hwmon").into_iter().find(|d| lire(d.join("name")) == nom)
}

fn maison() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// Dossier des réglages, dans l'ordre :
/// variable CENTRE_CONTROLE_CONFIG, ~/ia-locale/config s'il existe (installation d'origine),
/// sinon $XDG_CONFIG_HOME/centre-controle (~/.config/centre-controle).
pub fn dossier_config() -> PathBuf {
    if let Some(d) = std::env::var_os("CENTRE_CONTROLE_CONFIG") {
        return PathBuf::from(d);
    }
    let ia = maison().join("ia-locale/config");
    if ia.is_dir() {
        return ia;
    }
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| maison().join(".config"));
    xdg.join("centre-controle")
}

pub fn memo_fichier(nom: &str) -> Map<String, Value> {
    fs::read_to_string(dossier_config().join(nom))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn memo_maj(nom: &str, cle: &str, valeur: Value) {
    let mut d = memo_fichier(nom);
    d.insert(cle.into(), valeur);
    let dossier = dossier_config();
    let _ = fs::create_dir_all(&dossier);
    let _ = fs::write(dossier.join(nom), serde_json::to_string_pretty(&Value::Object(d)).unwrap_or_default());
}

/// Valeur du mémo principal (ventilation.json).
pub fn memo(cle: &str) -> Option<Value> {
    memo_fichier("ventilation.json").get(cle).cloned()
}
