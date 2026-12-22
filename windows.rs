// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Emplacement prévu pour une version Windows (NON écrite, NON testée).
//!
//! Le créateur du dépôt ne maintient pas de version Windows : ce fichier sert de point de départ
//! à qui voudra la faire dans un fork. Il compile seulement sous Windows (`#[cfg(windows)]`).
//! Chaque méthode dit où chercher ; le détail est dans WINDOWS.md. Toutes les pistes sont
//! à vérifier sur un vrai PC : rien ici n'a été essayé.
//!
//! Approche suggérée : appeler PowerShell (`powershell -NoProfile -Command …`) et lire sa sortie
//! en JSON (`ConvertTo-Json`), exactement comme le code Linux appelle `nvidia-smi`.

use crate::systeme::{Etat, Materiel, Mode};
use crate::Plateforme;

pub struct Windows;

const A_FAIRE: &str = "Pas encore disponible sous Windows (voir WINDOWS.md pour contribuer).";

impl Plateforme for Windows {
    fn etat(&self, _lent: bool) -> Etat {
        // Pistes :
        // - carte NVIDIA : nvidia-smi.exe existe aussi sous Windows, même requête que sous Linux ;
        // - températures : Get-CimInstance -Namespace root/WMI -ClassName MSAcpi_ThermalZoneTemperature
        //   (droits administrateur, pas sur tous les PC), ou l'espace WMI publié par LibreHardwareMonitor ;
        // - ventilateurs Dell/Alienware : interface WMI « WMAX » du firmware (celle d'AWCC et du pilote
        //   Linux alienware-wmi), voir WINDOWS.md.
        Etat::default()
    }
    fn modes(&self) -> Vec<Mode> {
        Vec::new()
    }
    fn regler_mode(&self, _id: &str) -> String {
        // Pistes : modes thermiques Dell par l'interface WMI WMAX ; sinon plans d'alimentation (powercfg /setactive).
        A_FAIRE.into()
    }
    fn basculer_g(&self) -> String {
        A_FAIRE.into()
    }
    fn regler_boost(&self, _valeurs: &[(String, i64)]) -> String {
        A_FAIRE.into()
    }
    fn regler_turbo(&self, _actif: bool) -> String {
        // Piste : powercfg, réglage « Processor performance boost mode » (PERFBOOSTMODE).
        A_FAIRE.into()
    }
    fn materiel(&self) -> Materiel {
        // Piste : Get-CimInstance Win32_ComputerSystem, Win32_Processor, Win32_VideoController, Win32_PhysicalMemory.
        Materiel {
            constructeur: String::new(),
            modele: String::new(),
            processeur: String::new(),
            cartes_graphiques: Vec::new(),
            profils: Vec::new(),
            power_profiles_daemon: false,
            modes: Vec::new(),
            ventilateurs: Vec::new(),
            turbo: None,
            clavier_retroeclaire: None,
            autres_capteurs: Vec::new(),
        }
    }
}
