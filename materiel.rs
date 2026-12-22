// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Détection du matériel : tout est lu sur la machine (DMI, /proc/cpuinfo, /sys, base pci.ids),
//! rien n'est écrit en dur pour un modèle précis. Un élément absent est simplement ignoré.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;

use crate::fichiers::*;

// ------------------------------------------------------------------ machine

/// Constructeur du PC, lu dans le DMI (« Dell Inc. » → « Dell », « LENOVO » → « LENOVO »).
pub fn constructeur() -> String {
    let v = lire("/sys/class/dmi/id/sys_vendor");
    let court = v.split_whitespace().next().unwrap_or("").trim_end_matches([',', '.']).to_string();
    if court.is_empty() { "Constructeur".into() } else { court }
}

/// Modèle du PC (DMI), ex. « Dell G16 7630 ».
pub fn modele() -> String {
    lire("/sys/class/dmi/id/product_name")
}

/// Nom lisible du processeur, lu dans /proc/cpuinfo.
/// « 13th Gen Intel(R) Core(TM) i9-13900HX » → « Intel Core i9-13900HX » ;
/// « AMD Ryzen 7 7840HS w/ Radeon 780M Graphics » → « AMD Ryzen 7 7840HS ».
pub fn nom_cpu() -> String {
    let texte = lire("/proc/cpuinfo");
    let brut = texte
        .lines()
        .find(|l| l.starts_with("model name") || l.starts_with("Model") || l.starts_with("Hardware"))
        .and_then(|l| l.split_once(':').map(|(_, v)| v.trim().to_string()))
        .unwrap_or_default();
    let mut n = brut.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    for coupe in [" w/ ", " with ", " @ "] {
        if let Some(i) = n.find(coupe) {
            n.truncate(i);
        }
    }
    if let Some(i) = n.find(" Gen ") {
        if n[..i].chars().next().is_some_and(|c| c.is_ascii_digit()) {
            n = n[i + 5..].to_string();
        }
    }
    let n = n.replace(" CPU", "").replace(" Processor", "");
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() { "Processeur".into() } else { n }
}

/// Température du processeur : coretemp (Intel), k10temp / zenpower (AMD), cpu_thermal (ARM),
/// sinon zone thermique du processeur.
pub fn temp_cpu() -> Option<i64> {
    let mut meilleur: Option<(u8, i64)> = None;
    for h in classe("hwmon") {
        let nom = lire(h.join("name"));
        for i in 1..=64 {
            let entree = h.join(format!("temp{i}_input"));
            if !entree.exists() {
                continue;
            }
            let lab = lire(h.join(format!("temp{i}_label")));
            let rang = match (nom.as_str(), lab.as_str()) {
                ("coretemp", l) if l.starts_with("Package") => 0,
                ("k10temp" | "zenpower", "Tdie") => 0,
                ("k10temp" | "zenpower", "Tctl") => 1,
                ("cpu_thermal" | "soc_thermal" | "cpu0_thermal", _) => 2,
                _ => continue,
            };
            if meilleur.is_none_or(|(r, _)| rang < r) {
                meilleur = Some((rang, lire_nb(&entree) / 1000));
            }
        }
    }
    if let Some((_, t)) = meilleur {
        return Some(t);
    }
    classe("thermal")
        .into_iter()
        .find(|z| matches!(lire(z.join("type")).as_str(), "x86_pkg_temp" | "cpu-thermal" | "TCPU"))
        .map(|z| lire_nb(z.join("temp")) / 1000)
}

// ------------------------------------------------------------------ cartes graphiques

#[derive(Clone, Debug, Serialize)]
pub struct CarteGraphique {
    /// adresse PCI, ex. « 0000:01:00.0 »
    pub pci: String,
    /// NVIDIA, AMD, Intel, ou le code du fabricant
    pub fabricant: String,
    /// « 10de:2860 »
    pub id: String,
    /// nom tiré de la base pci.ids
    pub nom: String,
    /// carte dédiée (pas celle qui affiche l'écran de démarrage)
    pub dediee: bool,
}

fn fabricant_pci(v: &str) -> String {
    match v {
        "10de" => "NVIDIA".into(),
        "1002" => "AMD".into(),
        "8086" => "Intel".into(),
        _ => v.to_string(),
    }
}

/// Nom d'un périphérique PCI d'après la base pci.ids installée par la distribution (hwdata / pciutils).
pub fn nom_pci(vendeur: &str, appareil: &str) -> Option<String> {
    let base = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids", "/usr/share/pci.ids"]
        .iter()
        .find_map(|f| std::fs::read_to_string(f).ok())?;
    let mut dans = false;
    for l in base.lines() {
        if !l.starts_with('\t') && !l.starts_with('#') {
            dans = l.starts_with(vendeur);
            continue;
        }
        if dans && !l.starts_with("\t\t") {
            if let Some(reste) = l.trim_start().strip_prefix(appareil) {
                let n = reste.trim();
                // « AD106M [GeForce RTX 4070 Max-Q / Mobile] » → le nom commercial entre crochets
                let n = match (n.find('['), n.rfind(']')) {
                    (Some(a), Some(b)) if b > a => &n[a + 1..b],
                    _ => n,
                };
                return Some(n.to_string());
            }
        }
    }
    None
}

/// Cartes graphiques présentes (classe PCI 0x03), les cartes dédiées en premier.
pub fn cartes_graphiques() -> Vec<CarteGraphique> {
    let mut v: Vec<CarteGraphique> = std::fs::read_dir("/sys/bus/pci/devices")
        .map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|d| lire(d.join("class")).starts_with("0x03"))
        .map(|d| {
            let ven = lire(d.join("vendor")).trim_start_matches("0x").to_string();
            let app = lire(d.join("device")).trim_start_matches("0x").to_string();
            let fabricant = fabricant_pci(&ven);
            let nom = nom_pci(&ven, &app)
                .map(|n| if n.contains(&fabricant) { n } else { format!("{fabricant} {n}") })
                .unwrap_or_else(|| fabricant.clone());
            CarteGraphique {
                pci: d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                id: format!("{ven}:{app}"),
                dediee: lire(d.join("boot_vga")) != "1",
                fabricant,
                nom: nom_court_gpu(&nom),
            }
        })
        .collect();
    v.sort_by_key(|c| (!c.dediee, c.pci.clone()));
    v
}

/// Carte suivie par l'application : la carte dédiée s'il y en a une, sinon la carte intégrée.
pub fn carte_principale() -> Option<CarteGraphique> {
    static C: OnceLock<Option<CarteGraphique>> = OnceLock::new();
    C.get_or_init(|| cartes_graphiques().into_iter().next()).clone()
}

pub fn dossier_pci(pci: &str) -> PathBuf {
    Path::new("/sys/bus/pci/devices").join(pci)
}

/// La carte est-elle éveillée ? (on ne la réveille jamais pour la lire)
pub fn eveillee(pci: &str) -> bool {
    !matches!(lire(dossier_pci(pci).join("power/runtime_status")).as_str(), "suspended" | "suspending")
}

/// « NVIDIA GeForce RTX 4070 Laptop GPU » → « NVIDIA RTX 4070 »
pub fn nom_court_gpu(n: &str) -> String {
    n.replace("GeForce ", "").replace(" Laptop GPU", "").replace(" Laptop", "").trim().to_string()
}

/// Nom de la carte graphique : celui donné par le pilote NVIDIA la dernière fois que la carte était
/// éveillée (plus précis), sinon celui de la base pci.ids.
pub fn nom_gpu() -> String {
    let Some(c) = carte_principale() else { return String::new() };
    if memo("nom_gpu_id").and_then(|v| v.as_str().map(String::from)).as_deref() == Some(c.id.as_str()) {
        if let Some(n) = memo("nom_gpu").and_then(|v| v.as_str().map(String::from)) {
            return n;
        }
    }
    c.nom
}

pub(crate) fn retenir_nom_gpu(id: &str, nom: &str) {
    if memo("nom_gpu").and_then(|x| x.as_str().map(String::from)).as_deref() != Some(nom) {
        memo_maj("ventilation.json", "nom_gpu", Value::from(nom));
    }
    if memo("nom_gpu_id").and_then(|x| x.as_str().map(String::from)).as_deref() != Some(id) {
        memo_maj("ventilation.json", "nom_gpu_id", Value::from(id));
    }
}

// ------------------------------------------------------------------ ventilateurs

#[derive(Clone, Debug, Default, Serialize)]
pub struct Ventilateur {
    /// « fan1 », « fan2 »…
    pub id: String,
    pub nom: String,
    /// tours par minute
    pub tours: i64,
    /// maximum annoncé par le pilote (0 = inconnu)
    pub max: i64,
    /// boost réglable en % (pilote alienware-wmi), None si le pilote ne le permet pas
    pub boost: Option<i64>,
    /// dossier hwmon du pilote
    #[serde(skip)]
    pub dossier: PathBuf,
}

/// Pilotes qui exposent des ventilateurs, par ordre de préférence (le premier qui en a gagne,
/// pour ne pas afficher deux fois les mêmes ventilateurs vus par deux pilotes).
const PILOTES_VENTILATEURS: [&str; 10] = [
    "alienware_wmi", "dell_smm", "thinkpad", "asus", "asus_wmi_sensors", "asus_ec_sensors",
    "hp_wmi_sensors", "msi_wmi_platform", "legion_hwmon", "acer_wmi",
];

fn nom_ventilateur(label: &str, i: u32) -> String {
    let l = label.to_lowercase();
    if l.contains("cpu") || l.contains("processor") {
        "Processeur".into()
    } else if l.contains("gpu") || l.contains("video") {
        "Carte graphique".into()
    } else if label.is_empty() {
        format!("Ventilateur {i}")
    } else {
        label.to_string()
    }
}

fn ventilateurs_de(h: &Path) -> Vec<Ventilateur> {
    let mut v = Vec::new();
    for i in 1..=8u32 {
        let id = format!("fan{i}");
        if !h.join(format!("{id}_input")).exists() {
            continue;
        }
        let label = lire(h.join(format!("{id}_label")));
        let tours = lire_nb(h.join(format!("{id}_input")));
        let boost = h.join(format!("{id}_boost"));
        v.push(Ventilateur {
            nom: nom_ventilateur(&label, i),
            tours,
            max: lire_nb(h.join(format!("{id}_max"))),
            boost: boost.exists().then(|| (lire_nb(&boost) as f64 * 100.0 / 255.0).round() as i64),
            dossier: h.to_path_buf(),
            id,
        });
    }
    v
}

/// Ventilateurs de la machine (portables : pilote du constructeur ; PC fixes : puce de la carte mère).
pub fn ventilateurs() -> Vec<Ventilateur> {
    let tous = classe("hwmon");
    for pilote in PILOTES_VENTILATEURS {
        if let Some(h) = tous.iter().find(|h| lire(h.join("name")) == pilote) {
            let v = ventilateurs_de(h);
            if !v.is_empty() {
                return v;
            }
        }
    }
    // autre pilote (nct6775, it87…) : seulement les ventilateurs branchés
    for h in &tous {
        let v: Vec<_> = ventilateurs_de(h).into_iter().filter(|f| f.tours > 0).collect();
        if !v.is_empty() {
            return v;
        }
    }
    Vec::new()
}

// ------------------------------------------------------------------ turbo du processeur

/// Fichier qui commande le turbo et s'il est « inversé » (no_turbo : 1 = coupé).
/// Intel : intel_pstate/no_turbo ; AMD et autres : cpufreq/boost.
pub fn turbo_fichier() -> Option<(PathBuf, bool)> {
    let intel = PathBuf::from("/sys/devices/system/cpu/intel_pstate/no_turbo");
    if intel.exists() {
        return Some((intel, true));
    }
    let autre = PathBuf::from("/sys/devices/system/cpu/cpufreq/boost");
    autre.exists().then_some((autre, false))
}

/// Pilotes du constructeur dont les sondes ont un libellé (Dell, Asus, HP, Lenovo, MSI…).
const PILOTES_SONDES: [&str; 6] = ["dell_ddv", "asus_ec_sensors", "asus_wmi_sensors", "hp_wmi_sensors", "msi_wmi_platform", "legion_hwmon"];

/// Noms bruts que les firmwares donnent à leurs sondes, et ce qu'on affiche à la place.
/// Comparaison sans tenir compte des majuscules. Un nom absent de la table s'affiche tel quel.
/// À compléter pour d'autres marques (voir CONTRIBUER.md).
const LIBELLES_SONDES: [(&str, &str); 8] = [
    ("Video", "GPU"),
    ("VGA", "GPU"),
    ("GFX", "GPU"),
    ("Graphics", "GPU"),
    ("dGPU", "GPU"),
    ("Charger", "Charger (circuit de charge)"),
    ("Ambient", "Ambiant (châssis)"),
    ("Skin", "Surface (châssis)"),
];

fn libelle_sonde(brut: &str) -> String {
    LIBELLES_SONDES
        .iter()
        .find(|(b, _)| b.eq_ignore_ascii_case(brut))
        .map(|(_, a)| a.to_string())
        .unwrap_or_else(|| brut.to_string())
}

/// Thermomètres annexes, découverts sur la machine. Les noms viennent de la machine elle-même :
/// références des sondes du constructeur (pilote dell_ddv, zones ACPI), modèle des SSD (nvme),
/// fabricant et référence de la batterie. Rien n'est supposé : un capteur absent n'est pas affiché.
pub fn autres_capteurs() -> Vec<(String, i64)> {
    let marque = constructeur();
    let mut out: Vec<(String, i64)> = Vec::new();
    // zone ACPI « AMBT » : sonde d'air ambiant du constructeur, dans le châssis
    if let Ok(d) = fs::read_dir("/sys/class/thermal") {
        let mut zones: Vec<_> = d.flatten().map(|z| z.path()).collect();
        zones.sort();
        for z in zones {
            if lire(z.join("type")) == "AMBT" {
                out.push((format!("{marque} · AMBT (air ambiant)"), lire_nb(z.join("temp")) / 1000));
            }
        }
    }
    let Ok(d) = fs::read_dir("/sys/class/hwmon") else { return out };
    let mut liste: Vec<_> = d.flatten().map(|h| h.path()).collect();
    liste.sort();
    let mut barrette = 0;
    let barrettes = barrettes_memorisees();
    for h in liste {
        let nom = lire(h.join("name"));
        let dev = h.join("device");
        for i in 1..=16 {
            let entree = h.join(format!("temp{i}_input"));
            if !entree.exists() {
                continue;
            }
            let lab = lire(h.join(format!("temp{i}_label")));
            let v = lire_nb(&entree) / 1000;
            let lisible = match nom.as_str() {
                // sondes du constructeur, avec leur référence d'origine (sauf « Unknown »)
                n if PILOTES_SONDES.contains(&n) && !lab.is_empty() && lab != "Unknown" => format!("{marque} · {}", libelle_sonde(&lab)),
                // SSD : modèle lu sur le disque
                "nvme" if lab == "Composite" => {
                    let m = nom_court_disque(&lire(dev.join("model")));
                    if m.is_empty() { "SSD".into() } else { m }
                }
                // barrettes de mémoire : la sonde est sur la barrette (puce SPD5118)
                "spd5118" | "jc42" => {
                    barrette += 1;
                    match barrettes.get(barrette - 1) {
                        Some(b) => format!("Mémoire · {}", nom_barrette(b)),
                        None => format!("Mémoire · barrette {barrette}"),
                    }
                }
                // batterie : fabricant et référence lus sur la batterie
                n if n.starts_with("BAT") => {
                    // la référence suffit (le fabricant des cellules, ex. « SMP », n'apporte rien)
                    let r = lire(dev.join("model_name"));
                    let r = if r.is_empty() { lire(dev.join("manufacturer")) } else { r };
                    let r = r.trim();
                    if r.is_empty() { "Batterie".into() } else { format!("Batterie · {r}") }
                }
                _ => continue,
            };
            out.push((lisible, v));
        }
    }
    out
}

/// Constructeur du PC, lu dans le DMI (« Dell Inc. » → « Dell »).
/// « BC901 NVMe SK hynix 1024GB » → « SK hynix 1024GB » ; « Samsung SSD 990 PRO 2TB » → « Samsung 990 PRO 2TB »
fn nom_court_disque(m: &str) -> String {
    let mots: Vec<&str> = m.split_whitespace().filter(|w| !w.eq_ignore_ascii_case("nvme") && !w.eq_ignore_ascii_case("ssd")).collect();
    let debut = mots.iter().position(|w| w.chars().all(|c| c.is_alphabetic() || c == '-')).unwrap_or(0);
    mots[debut..].join(" ")
}

const MEMOIRE: &str = "memoire.json";

/// Barrettes de mémoire relevées une fois par `sudo centre-controle memoire` (marque + taille).
pub fn barrettes_memorisees() -> Vec<String> {
    memo_fichier(MEMOIRE)
        .get("barrettes")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

/// À lancer avec sudo : lit les barrettes dans le DMI (dmidecode) et l'enregistre pour l'utilisateur.
#[cfg(not(unix))]
pub fn relever_memoire() -> Result<String, String> {
    Err("seulement sous Linux".into())
}

#[cfg(unix)]
pub fn relever_memoire() -> Result<String, String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("à lancer avec sudo : sudo centre-controle memoire".into());
    }
    let sortie = Command::new("dmidecode").args(["-t", "17"]).output().map_err(|_| "dmidecode introuvable (paquet « dmidecode »)")?;
    let texte = String::from_utf8_lossy(&sortie.stdout);
    let mut barrettes = Vec::new();
    for bloc in texte.split("Memory Device").skip(1) {
        let champ = |nom: &str| {
            bloc.lines()
                .find_map(|l| l.trim().strip_prefix(&format!("{nom}:")).map(|v| v.trim().to_string()))
                .unwrap_or_default()
        };
        let taille = champ("Size");
        if taille.is_empty() || taille.starts_with("No Module") {
            continue;
        }
        let marque = champ("Manufacturer");
        let taille = taille.replace(" GiB", " Go").replace(" GB", " Go").replace(" MiB", " Mo").replace(" MB", " Mo");
        barrettes.push(if marque.is_empty() || marque.eq_ignore_ascii_case("unknown") { taille } else { format!("{marque} {taille}") });
    }
    if barrettes.is_empty() {
        return Err("aucune barrette trouvée dans le DMI".into());
    }
    // enregistrer chez l'utilisateur qui a lancé sudo (et lui rendre le fichier)
    let (uid, gid) = (
        std::env::var("SUDO_UID").ok().and_then(|v| v.parse::<u32>().ok()),
        std::env::var("SUDO_GID").ok().and_then(|v| v.parse::<u32>().ok()),
    );
    if let Some(uid) = uid {
        let pw = unsafe { libc::getpwuid(uid) };
        if !pw.is_null() {
            let maison = unsafe { std::ffi::CStr::from_ptr((*pw).pw_dir) }.to_string_lossy().to_string();
            unsafe { std::env::set_var("HOME", &maison) };
            let ia = std::path::Path::new(&maison).join("ia-locale/config");
            let dossier = if ia.is_dir() { ia } else { std::path::Path::new(&maison).join(".config/centre-controle") };
            unsafe { std::env::set_var("CENTRE_CONTROLE_CONFIG", &dossier) };
        }
    }
    memo_maj(MEMOIRE, "barrettes", Value::from(barrettes.clone()));
    if let (Some(uid), Some(gid)) = (uid, gid) {
        let f = dossier_config().join(MEMOIRE);
        let c = std::ffi::CString::new(f.as_os_str().as_encoded_bytes()).unwrap();
        let d = std::ffi::CString::new(dossier_config().as_os_str().as_encoded_bytes()).unwrap();
        unsafe {
            libc::chown(d.as_ptr(), uid, gid);
            libc::chown(c.as_ptr(), uid, gid);
        }
    }
    Ok(format!("Barrettes relevées : {}.", barrettes.join(", ")))
}

/// Codes fabricant JEDEC JEP106 (octet de banque avec parité, puis octet du fabricant),
/// tels que le DMI les donne quand il n'écrit pas le nom. À compléter (voir CONTRIBUER.md).
const FABRICANTS_MEMOIRE: [(&str, &str); 17] = [
    ("80CE", "Samsung"),
    ("80AD", "SK hynix"),
    ("802C", "Micron"),
    ("859B", "Crucial"),
    ("830B", "Nanya"),
    ("02FE", "Elpida"),
    ("8551", "Qimonda"),
    ("0198", "Kingston"),
    ("029E", "Corsair"),
    ("04CD", "G.Skill"),
    ("04CB", "ADATA"),
    ("04EF", "Team Group"),
    ("8502", "Patriot"),
    ("0443", "Ramaxel"),
    ("017A", "Apacer"),
    ("014F", "Transcend"),
    ("0194", "Smart Modular"),
];

/// Le DMI donne parfois la marque sous forme de code JEDEC (« 859B0000802C » : 2 octets fabricant
/// du module, puis 2 octets fabricant des puces). On le traduit avec la table JEDEC JEP106.
fn marque_jedec(code: &str) -> Option<&'static str> {
    let c = code.to_ascii_uppercase();
    if c.len() < 4 {
        return None;
    }
    // certains BIOS écrivent les deux octets à l'envers (« 9801 » pour Kingston « 0198 »)
    let (a, b) = (&c[..4], format!("{}{}", &c[2..4], &c[..2]));
    FABRICANTS_MEMOIRE.iter().find(|(k, _)| *k == a || *k == b).map(|(_, v)| *v)
}

/// « 859B0000802C 32 GiB » → « Crucial 32 Go » ; un nom déjà lisible est gardé tel quel.
fn nom_barrette(b: &str) -> String {
    let mut mots: Vec<String> = b.split_whitespace().map(String::from).collect();
    if let Some(m) = mots.first() {
        if m.len() >= 4 && m.chars().all(|c| c.is_ascii_hexdigit()) {
            if let Some(nom) = marque_jedec(m) {
                mots[0] = nom.into();
            }
        }
    }
    mots.join(" ").replace(" GiB", " Go").replace(" MiB", " Mo")
}
