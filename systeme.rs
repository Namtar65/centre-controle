// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! État de la machine et réglages : profils d'énergie (platform_profile du noyau et
//! power-profiles-daemon par D-Bus), boost des ventilateurs, turbo du processeur.
//! Tout est découvert sur la machine : un PC qui n'a pas un réglage ne le propose simplement pas.

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;

pub use crate::fichiers::*;
pub use crate::materiel::*;

// ------------------------------------------------------------------ modes

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Mode {
    /// identifiant stable (ligne de commande, raccourcis) : silencieux, equilibre, performance, gmode, frais, manuel
    pub id: &'static str,
    pub nom: &'static str,
    pub aide: &'static str,
    /// valeurs de platform_profile acceptées pour ce mode (la première présente est utilisée)
    pub valeurs: &'static [&'static str],
    /// profil power-profiles-daemon équivalent, s'il existe (le bureau reste alors d'accord)
    pub ppd: Option<&'static str>,
}

const CATALOGUE: [Mode; 6] = [
    Mode { id: "silencieux", nom: "Silencieux", aide: "ventilateurs au plus bas, moins de puissance", valeurs: &["quiet", "low-power"], ppd: Some("power-saver") },
    Mode { id: "equilibre", nom: "Équilibré", aide: "réglage par défaut", valeurs: &["balanced"], ppd: Some("balanced") },
    Mode { id: "performance", nom: "Performance", aide: "plus de puissance que Équilibré, sans pousser les ventilateurs au maximum", valeurs: &["balanced-performance"], ppd: None },
    Mode { id: "gmode", nom: "Performance max", aide: "puissance maximale, ventilateurs à fond", valeurs: &["performance"], ppd: Some("performance") },
    Mode { id: "frais", nom: "Frais", aide: "privilégie un châssis froid (mode « Cool » du constructeur)", valeurs: &["cool"], ppd: None },
    Mode { id: "manuel", nom: "Manuel (boost)", aide: "tu règles toi-même le boost de chaque ventilateur", valeurs: &["custom"], ppd: None },
];

/// Modes proposés par CETTE machine (calculés une fois).
pub fn modes() -> &'static [Mode] {
    static M: OnceLock<Vec<Mode>> = OnceLock::new();
    M.get_or_init(|| {
        let ps = profils();
        let ppd = ppd_present();
        let boost = ventilateurs().iter().any(|v| v.boost.is_some());
        // Dell/Alienware appellent « G-mode » le mode le plus puissant
        let alienware = ps.iter().any(|p| p.pilote == "alienware-wmi");
        CATALOGUE
            .iter()
            .filter(|m| {
                let present = ps.iter().any(|p| m.valeurs.iter().any(|v| p.choix.iter().any(|c| c == v)));
                match m.id {
                    "manuel" => present && boost,
                    _ if ps.is_empty() => ppd && m.ppd.is_some(),
                    _ => present,
                }
            })
            .map(|m| {
                let mut m = *m;
                if m.id == "gmode" && alienware {
                    m.nom = "G-mode";
                    m.aide = "puissance maximale, ventilateurs à fond (le mode « G » de Dell)";
                }
                m
            })
            .collect()
    })
}

pub fn mode(id: &str) -> Option<&'static Mode> {
    modes().iter().find(|m| m.id == id)
}

fn valeur_vers_mode(v: &str) -> &'static str {
    CATALOGUE.iter().find(|m| m.valeurs.contains(&v)).map(|m| m.id).unwrap_or("")
}

// ------------------------------------------------------------------ profils du noyau

#[derive(Clone, Debug, Serialize)]
pub struct Profil {
    /// pilote du noyau (alienware-wmi, dell-pc, thinkpad_acpi, asus-wmi, hp-wmi, ideapad_acpi…)
    pub pilote: String,
    pub choix: Vec<String>,
    pub actuel: String,
    pub ecrivable: bool,
    #[serde(skip)]
    pub fichier: PathBuf,
}

/// Gestionnaires de profils : /sys/class/platform-profile (noyau 6.14+),
/// sinon l'ancien fichier unique /sys/firmware/acpi/platform_profile.
pub fn profils() -> Vec<Profil> {
    let mut v: Vec<Profil> = classe("platform-profile")
        .into_iter()
        .map(|d| Profil {
            pilote: lire(d.join("name")),
            choix: lire(d.join("choices")).split_whitespace().map(String::from).collect(),
            actuel: lire(d.join("profile")),
            ecrivable: ecrivable(d.join("profile")),
            fichier: d.join("profile"),
        })
        .collect();
    let ancien = PathBuf::from("/sys/firmware/acpi/platform_profile");
    if v.is_empty() && ancien.exists() {
        v.push(Profil {
            pilote: "acpi".into(),
            choix: lire("/sys/firmware/acpi/platform_profile_choices").split_whitespace().map(String::from).collect(),
            actuel: lire(&ancien),
            ecrivable: ecrivable(&ancien),
            fichier: ancien,
        });
    }
    v
}

/// Le gestionnaire qui a le plus de choix (celui du constructeur, en général).
fn principal(ps: &[Profil]) -> Option<&Profil> {
    ps.iter().fold(None, |m: Option<&Profil>, p| match m {
        Some(x) if x.choix.len() >= p.choix.len() => Some(x),
        _ => Some(p),
    })
}

pub fn mode_actuel() -> String {
    let ps = profils();
    if ps.is_empty() {
        return match ppd_actif().as_str() {
            "power-saver" => "silencieux",
            "balanced" => "equilibre",
            "performance" => "gmode",
            _ => "",
        }
        .into();
    }
    if mode("frais").is_some() && ps.iter().any(|p| p.actuel == "cool") {
        return "frais".into();
    }
    principal(&ps).map(|p| valeur_vers_mode(&p.actuel).to_string()).unwrap_or_default()
}

/// Ce mode peut-il être appliqué sans mot de passe ?
pub fn mode_possible(m: &Mode) -> bool {
    if m.ppd.is_some() && ppd_present() {
        return true;
    }
    profils().iter().any(|p| p.ecrivable && m.valeurs.iter().any(|v| p.choix.iter().any(|c| c == v)))
}

// ------------------------------------------------------------------ power-profiles-daemon (D-Bus)

fn bus_systeme() -> Option<&'static zbus::blocking::Connection> {
    static C: OnceLock<Option<zbus::blocking::Connection>> = OnceLock::new();
    C.get_or_init(|| zbus::blocking::Connection::system().ok()).as_ref()
}

fn ppd() -> Option<zbus::blocking::Proxy<'static>> {
    zbus::blocking::proxy::Builder::new(bus_systeme()?)
        .destination("org.freedesktop.UPower.PowerProfiles")
        .ok()?
        .path("/org/freedesktop/UPower/PowerProfiles")
        .ok()?
        .interface("org.freedesktop.UPower.PowerProfiles")
        .ok()?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .ok()
}

/// Profil actif de power-profiles-daemon (ou tuned-ppd), chaîne vide s'il n'est pas installé.
pub fn ppd_actif() -> String {
    ppd().and_then(|p| p.get_property::<String>("ActiveProfile").ok()).unwrap_or_default()
}

pub fn ppd_present() -> bool {
    !ppd_actif().is_empty()
}

fn ppd_regler(profil: &str) -> Result<(), String> {
    let p = ppd().ok_or("power-profiles-daemon introuvable")?;
    p.set_property("ActiveProfile", profil).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ état

#[derive(Clone, Debug, Default, Serialize)]
pub struct Graphique {
    pub presente: bool,
    pub nom: String,
    pub fabricant: String,
    pub eveillee: bool,
    pub boost_dynamique: bool,
    /// consommation en W (carte éveillée seulement)
    pub conso: Option<f64>,
    pub limite: f64,
    pub defaut: f64,
    pub max: f64,
    /// état de puissance NVIDIA (P0 … P8)
    pub pstate: String,
    pub temp: Option<i64>,
    pub bridee: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Etat {
    pub temp_cpu: Option<i64>,
    /// capteurs du firmware (alienware-wmi), en secours
    pub temp_cpu_firmware: Option<i64>,
    pub temp_gpu_firmware: Option<i64>,
    pub ventilateurs: Vec<Ventilateur>,
    /// profil du gestionnaire principal, tel quel
    pub firmware: String,
    pub mode: String,
    pub possibles: Vec<(&'static str, bool)>,
    pub ecriture_boost: bool,
    pub turbo_dispo: bool,
    pub turbo: bool,
    pub turbo_ecriture: bool,
    pub conflits: Vec<String>,
    pub graphique: Graphique,
    /// autres thermomètres trouvés sur la machine : (nom lisible, °C)
    pub autres: Vec<(String, i64)>,
}

impl Etat {
    pub fn possible(&self, id: &str) -> bool {
        self.possibles.iter().any(|(m, ok)| *m == id && *ok)
    }
    pub fn temp_processeur(&self) -> i64 {
        self.temp_cpu.or(self.temp_cpu_firmware).unwrap_or(0)
    }
    pub fn temp_graphique(&self) -> i64 {
        self.graphique.temp.or(self.temp_gpu_firmware).unwrap_or(0)
    }
}

/// Outils connus pour reprendre la main sur les ventilateurs dans notre dos.
fn conflits() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc") else { return out };
    let mut lignes = String::new();
    for d in dir.flatten() {
        if d.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(c) = std::fs::read(d.path().join("cmdline")) {
                lignes.push_str(&String::from_utf8_lossy(&c).replace('\0', " "));
                lignes.push('\n');
            }
        }
    }
    let bas = lignes.to_lowercase();
    if lignes.contains("awcc -d") {
        out.push("le service AWCC (awccd) tourne encore et peut changer le mode dans ton dos".into());
    }
    if lignes.contains("awcc --gui") {
        out.push("la fenêtre AWCC est ouverte".into());
    }
    if bas.contains("dell-g-series-controller") {
        out.push("Dell G-Series Controller est ouvert".into());
    }
    for (motif, nom) in [("asusctl", "asusctl"), ("lenovolegionlinux", "LenovoLegionLinux"), ("legion_gui", "LenovoLegionLinux")] {
        if bas.contains(motif) && !out.iter().any(|o| o.contains(nom)) {
            out.push(format!("{nom} tourne aussi et peut changer le mode dans ton dos"));
        }
    }
    out
}

fn service_actif(nom: &str) -> bool {
    Command::new("systemctl").args(["is-active", "--quiet", nom]).status().map(|s| s.success()).unwrap_or(false)
}

/// Carte graphique principale. Elle n'est lue que si elle est déjà éveillée (on ne la réveille jamais).
/// NVIDIA : nvidia-smi ; AMD / Intel : capteurs hwmon du pilote (amdgpu, i915, xe).
pub fn graphique(lent: bool) -> Graphique {
    let Some(c) = carte_principale() else { return Graphique::default() };
    let mut g = Graphique { presente: true, nom: nom_gpu(), fabricant: c.fabricant.clone(), eveillee: eveillee(&c.pci), ..Default::default() };
    if c.fabricant == "NVIDIA" {
        if lent {
            g.boost_dynamique = service_actif("nvidia-powerd");
        }
        if g.eveillee {
            if let Ok(o) = Command::new("nvidia-smi")
                .args([
                    "-i",
                    &c.pci,
                    "--query-gpu=power.draw,enforced.power.limit,power.default_limit,power.max_limit,pstate,temperature.gpu,name",
                    "--format=csv,noheader,nounits",
                ])
                .output()
            {
                let t = String::from_utf8_lossy(&o.stdout);
                let v: Vec<&str> = t.trim().split(',').map(str::trim).collect();
                if v.len() >= 7 {
                    let nom = nom_court_gpu(v[6]);
                    retenir_nom_gpu(&c.id, &nom);
                    g.nom = nom;
                }
                if v.len() >= 6 {
                    g.conso = v[0].parse().ok();
                    g.limite = v[1].parse().unwrap_or(0.0);
                    g.defaut = v[2].parse().unwrap_or(0.0);
                    g.max = v[3].parse().unwrap_or(0.0);
                    g.pstate = v[4].to_string();
                    g.temp = v[5].parse().ok();
                    // au repos (P5-P8) la limite affichée peut rester basse : on ne juge que sous charge
                    g.bridee = g.limite < 0.5 * g.defaut && matches!(g.pstate.as_str(), "P0" | "P1" | "P2" | "P3");
                }
            }
        }
    } else if g.eveillee {
        // capteurs du pilote graphique : /sys/bus/pci/devices/<carte>/hwmon/hwmonN
        let h = std::fs::read_dir(dossier_pci(&c.pci).join("hwmon")).ok().and_then(|d| d.flatten().next()).map(|e| e.path());
        if let Some(h) = h {
            let mut temp = None;
            for i in 1..=8 {
                let f = h.join(format!("temp{i}_input"));
                if f.exists() {
                    let lab = lire(h.join(format!("temp{i}_label")));
                    if temp.is_none() || lab == "edge" {
                        temp = Some(lire_nb(&f) / 1000);
                    }
                }
            }
            g.temp = temp;
            let w = |n: &str| {
                let f = h.join(n);
                f.exists().then(|| lire_nb(&f) as f64 / 1_000_000.0)
            };
            g.conso = w("power1_average").or_else(|| w("power1_input"));
            g.limite = w("power1_cap").unwrap_or(0.0);
            g.defaut = w("power1_cap_default").unwrap_or(0.0);
            g.max = w("power1_cap_max").unwrap_or(0.0);
        }
    }
    g
}

/// Lecture de tous les capteurs. `lent` ajoute les vérifications plus coûteuses
/// (outils concurrents, power-profiles-daemon, service NVIDIA) : à faire toutes les ~10 s.
pub fn etat(lent: bool) -> Etat {
    let ps = profils();
    let mut e = Etat {
        firmware: principal(&ps).map(|p| p.actuel.clone()).unwrap_or_default(),
        temp_cpu: temp_cpu(),
        ventilateurs: ventilateurs(),
        ..Default::default()
    };
    if let Some((f, inverse)) = turbo_fichier() {
        e.turbo_dispo = true;
        e.turbo = (lire(&f) == "1") != inverse;
        e.turbo_ecriture = ecrivable(&f);
    }
    if let Some(aw) = hwmon("alienware_wmi") {
        for i in 1..=4 {
            let lab = lire(aw.join(format!("temp{i}_label")));
            if lab.is_empty() {
                continue;
            }
            let v = Some(lire_nb(aw.join(format!("temp{i}_input"))) / 1000);
            if lab == "CPU" { e.temp_cpu_firmware = v } else { e.temp_gpu_firmware = v }
        }
    }
    e.autres = autres_capteurs();
    e.mode = mode_actuel();
    e.possibles = modes().iter().map(|m| (m.id, mode_possible(m))).collect();
    e.ecriture_boost = e.ventilateurs.iter().any(|v| v.boost.is_some())
        && e.ventilateurs.iter().filter(|v| v.boost.is_some()).all(|v| ecrivable(v.dossier.join(format!("{}_boost", v.id))))
        && e.possible("manuel");
    if lent {
        e.conflits = conflits();
        // le firmware dit la vérité ; power-profiles-daemon peut avoir été doublé par un autre outil
        let ppd = ppd_actif();
        if !ps.is_empty() {
            if let Some(attendu) = modes().iter().find(|m| m.ppd == Some(ppd.as_str())) {
                if ["silencieux", "equilibre", "gmode"].contains(&e.mode.as_str()) && attendu.id != e.mode {
                    let actuel = mode(&e.mode).map(|m| m.nom).unwrap_or("?");
                    e.conflits.push(format!(
                        "le bureau affiche « {} » mais la machine est en « {actuel} » : un autre outil a changé le mode",
                        attendu.nom
                    ));
                }
            }
        }
    }
    e.graphique = graphique(lent);
    if e.graphique.bridee {
        let g = &e.graphique;
        e.conflits.push(format!(
            "la carte graphique est bridée à {:.0} W (normal : {:.0} W){}",
            g.limite,
            g.defaut,
            if g.boost_dynamique { "" } else { " ; Dynamic Boost (nvidia-powerd) est éteint" }
        ));
    }
    e
}

// ------------------------------------------------------------------ réglages

const REGLE: &str = "il faut d'abord installer la règle système (systeme/72-ia-ventilation.rules)";

fn boosts_a_zero() {
    for v in ventilateurs().iter().filter(|v| v.boost.is_some()) {
        let f = v.dossier.join(format!("{}_boost", v.id));
        if lire(&f) != "0" {
            ecrire(&f, 0);
        }
    }
}

/// Écrit directement un mode dans les gestionnaires de profils du noyau.
fn ecrire_mode(m: &Mode) -> bool {
    let ps = profils();
    let mut ok = false;
    // d'abord ceux qui n'ont pas ce mode (ex. « cool » n'existe que sur dell-pc) : on les met au plus proche
    for p in ps.iter().filter(|p| !m.valeurs.iter().any(|v| p.choix.iter().any(|c| c == v))) {
        if m.id == "frais" && p.choix.iter().any(|c| c == "quiet") {
            ecrire(&p.fichier, "quiet");
        } else if p.actuel == "cool" && p.choix.iter().any(|c| c == "balanced") {
            ecrire(&p.fichier, "balanced");
        }
    }
    for p in &ps {
        if let Some(v) = m.valeurs.iter().find(|v| p.choix.iter().any(|c| c == *v)) {
            ok |= ecrire(&p.fichier, v);
        }
    }
    ok
}

pub fn regler_mode(id: &str) -> String {
    let Some(m) = mode(id) else { return "Mode inconnu sur cette machine.".into() };
    if id != "manuel" {
        boosts_a_zero();
    }
    let ppd = m.ppd.filter(|_| ppd_present());
    let Some(ppd) = ppd else {
        // pas d'équivalent power-profiles-daemon (ou pas de PPD) : écriture directe
        if !mode_possible(m) || !ecrire_mode(m) {
            return format!("Mode {} impossible : {REGLE}.", m.nom);
        }
        return format!("Mode {} activé.{}", m.nom, if id == "manuel" { " Règle le boost des ventilateurs." } else { "" });
    };
    // en sortant d'un mode hors PPD, remettre le firmware d'aplomb, sinon PPD croit être déjà dans le bon mode
    if mode_actuel() != id {
        let ps = profils();
        if let Some(p) = principal(&ps) {
            if p.ecrivable {
                if let Some(v) = m.valeurs.iter().find(|v| p.choix.iter().any(|c| c == *v)) {
                    ecrire(&p.fichier, v);
                }
            }
        }
    }
    if let Err(err) = ppd_regler(ppd) {
        return format!("Échec : {err}");
    }
    if !profils().is_empty() && mode_actuel() != id {
        // changé dans le dos de PPD : on le force à réécrire
        let _ = ppd_regler(if ppd != "balanced" { "balanced" } else { "power-saver" });
        let _ = ppd_regler(ppd);
    }
    if !profils().is_empty() && mode_actuel() != id {
        let ps = profils();
        let fw = principal(&ps).map(|p| p.actuel.clone()).unwrap_or_default();
        return format!("Mode {} demandé, mais le firmware est resté en « {fw} » : un autre outil le reprend.", m.nom);
    }
    format!("Mode {} activé.", m.nom)
}

/// Mode le plus puissant ↔ mode d'avant (touche G des Dell, ou raccourci).
pub fn basculer_g() -> String {
    if mode("gmode").is_none() {
        return "Cette machine n'a pas de mode « performance ».".into();
    }
    let actuel = mode_actuel();
    if actuel == "gmode" {
        let avant = memo("avant_g").and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        let cible = if avant.is_empty() || avant == "gmode" || mode(&avant).is_none() { "equilibre".to_string() } else { avant };
        regler_mode(&cible)
    } else {
        memo_maj("ventilation.json", "avant_g", Value::from(if actuel.is_empty() { "equilibre" } else { &actuel }));
        regler_mode("gmode")
    }
}

/// Boost en % par ventilateur (« fan1 », « fan2 »…) ; passe en mode manuel.
pub fn regler_boost(valeurs: &[(String, i64)]) -> String {
    let vents = ventilateurs();
    if !vents.iter().any(|v| v.boost.is_some()) {
        return "Le boost des ventilateurs n'est pas réglable sur cette machine.".into();
    }
    if mode_actuel() != "manuel" {
        match mode("manuel") {
            Some(m) if ecrire_mode(m) => {}
            _ => return format!("Boost impossible : {REGLE}."),
        }
    }
    for (n, pct) in valeurs {
        let Some(v) = vents.iter().find(|v| &v.id == n && v.boost.is_some()) else { continue };
        let pct = (*pct).clamp(0, 100);
        if !ecrire(v.dossier.join(format!("{n}_boost")), (pct as f64 * 255.0 / 100.0).round() as i64) {
            return format!("Écriture refusée sur {n}_boost (règle système absente ?).");
        }
    }
    let liste: Vec<String> = valeurs.iter().map(|(n, v)| format!("{n} {v} %")).collect();
    format!("Boost appliqué : {}.", liste.join(", "))
}

pub fn regler_turbo(actif: bool) -> String {
    let Some((f, inverse)) = turbo_fichier() else { return "Pas de réglage du turbo sur cette machine.".into() };
    if !ecrire(&f, if actif != inverse { 1 } else { 0 }) {
        return "Turbo : il faut d'abord installer la règle système (systeme/ia-ventilation.conf).".into();
    }
    if actif { "Turbo du processeur activé.".into() } else { "Turbo du processeur désactivé (plus frais et plus silencieux).".into() }
}

// ------------------------------------------------------------------ résumé du matériel

#[derive(Debug, Serialize)]
pub struct ModeDispo {
    pub id: &'static str,
    pub nom: &'static str,
    pub possible: bool,
}

/// Ce que l'application a trouvé sur la machine (commande `centre-controle materiel --json`).
#[derive(Debug, Serialize)]
pub struct Materiel {
    pub constructeur: String,
    pub modele: String,
    pub processeur: String,
    pub cartes_graphiques: Vec<CarteGraphique>,
    pub profils: Vec<Profil>,
    pub power_profiles_daemon: bool,
    pub modes: Vec<ModeDispo>,
    pub ventilateurs: Vec<Ventilateur>,
    pub turbo: Option<String>,
    pub clavier_retroeclaire: Option<String>,
    pub autres_capteurs: Vec<String>,
}

pub fn materiel() -> Materiel {
    Materiel {
        constructeur: constructeur(),
        modele: modele(),
        processeur: nom_cpu(),
        cartes_graphiques: cartes_graphiques(),
        profils: profils(),
        power_profiles_daemon: ppd_present(),
        modes: modes().iter().map(|m| ModeDispo { id: m.id, nom: m.nom, possible: mode_possible(m) }).collect(),
        ventilateurs: ventilateurs(),
        turbo: turbo_fichier().map(|(f, _)| f.display().to_string()),
        #[cfg(unix)]
        clavier_retroeclaire: crate::clavier::peripherique().map(|p| format!("Alienware AW-ELC ({})", p.display())),
        #[cfg(not(unix))]
        clavier_retroeclaire: None,
        autres_capteurs: autres_capteurs().into_iter().map(|(n, _)| n).collect(),
    }
}
