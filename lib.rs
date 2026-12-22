// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! # centre-controle-noyau
//!
//! Le cœur du Centre de contrôle, sans interface graphique : capteurs (températures, ventilateurs,
//! carte graphique), profils d'énergie, boost des ventilateurs, turbo du processeur et clavier
//! rétroéclairé Alienware AW-ELC. Tout est **découvert sur la machine** : rien n'est écrit en dur
//! pour un modèle de PC, un réglage absent n'est simplement pas proposé.
//!
//! Pour l'utiliser dans un autre programme (Rust) :
//!
//! ```no_run
//! use centre_controle_noyau::{plateforme, Plateforme};
//! let p = plateforme();
//! let e = p.etat(false);
//! println!("processeur : {:?} °C, mode : {}", e.temp_cpu, e.mode);
//! for m in p.modes() { println!("mode possible : {} ({})", m.nom, m.id); }
//! ```
//!
//! Depuis un autre langage, le plus simple est la ligne de commande :
//! `centre-controle etat --json` et `centre-controle materiel --json`.
//!
//! Écrit par Claude (une intelligence artificielle d'Anthropic), voir NOTICE.

#[cfg(unix)]
pub mod clavier;
pub mod fichiers;
pub mod materiel;
pub mod systeme;
#[cfg(windows)]
pub mod windows;

pub use systeme::{Etat, Graphique, Materiel, Mode};

/// Tout ce qu'une interface (ou une autre suite logicielle) demande au matériel.
/// L'implémentation Linux est [`Linux`] ; une version Windows aurait sa propre implémentation
/// (voir `windows.rs` et WINDOWS.md) sans rien changer aux interfaces qui s'en servent.
pub trait Plateforme: Send + Sync {
    /// Lecture des capteurs. `lent` = vérifications plus coûteuses (à faire toutes les ~10 s).
    fn etat(&self, lent: bool) -> Etat;
    /// Modes proposés par cette machine.
    fn modes(&self) -> Vec<Mode>;
    /// Applique un mode (« silencieux », « equilibre », « performance », « gmode », « frais », « manuel ») ;
    /// renvoie une phrase à montrer à l'utilisateur.
    fn regler_mode(&self, id: &str) -> String;
    /// Mode le plus puissant ↔ mode d'avant.
    fn basculer_g(&self) -> String;
    /// Boost des ventilateurs en %, par identifiant (« fan1 »…).
    fn regler_boost(&self, valeurs: &[(String, i64)]) -> String;
    /// Turbo du processeur.
    fn regler_turbo(&self, actif: bool) -> String;
    /// Résumé de ce qui a été détecté.
    fn materiel(&self) -> Materiel;
}

/// Linux : interfaces du noyau (/sys) et power-profiles-daemon par D-Bus.
pub struct Linux;

impl Plateforme for Linux {
    fn etat(&self, lent: bool) -> Etat {
        systeme::etat(lent)
    }
    fn modes(&self) -> Vec<Mode> {
        systeme::modes().to_vec()
    }
    fn regler_mode(&self, id: &str) -> String {
        systeme::regler_mode(id)
    }
    fn basculer_g(&self) -> String {
        systeme::basculer_g()
    }
    fn regler_boost(&self, valeurs: &[(String, i64)]) -> String {
        systeme::regler_boost(valeurs)
    }
    fn regler_turbo(&self, actif: bool) -> String {
        systeme::regler_turbo(actif)
    }
    fn materiel(&self) -> Materiel {
        systeme::materiel()
    }
}

/// La plateforme de la machine courante.
pub fn plateforme() -> Box<dyn Plateforme> {
    #[cfg(windows)]
    {
        Box::new(windows::Windows)
    }
    #[cfg(not(windows))]
    {
        Box::new(Linux)
    }
}
