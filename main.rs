// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Centre de contrôle pour PC portables sous Linux, en Rust avec GTK 4 et libadwaita.
//! Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia — voir NOTICE.
//!
//!   centre-controle                      ouvre la fenêtre et l'icône près de l'horloge
//!   centre-controle --cache              démarre réduit près de l'horloge (démarrage de session)
//!   centre-controle etat [--json]        état complet dans le terminal (ou en JSON pour un autre programme)
//!   centre-controle materiel [--json]    ce qui a été détecté sur cette machine
//!   centre-controle mode <m>             silencieux | equilibre | performance | gmode | frais | manuel
//!                                        (seulement ceux que la machine propose : voir « materiel »)
//!   centre-controle basculer-g           G-mode ↔ mode d'avant, avec notification
//!   centre-controle boost <cpu> <gpu>    boost des ventilateurs en % (passe en mode manuel)
//!   centre-controle turbo on|off         turbo du processeur
//!   centre-controle clavier <effet> [RRGGBB] [RRGGBB]   statique | respiration | fondu | eteint
//!   centre-controle luminosite <0-100>   luminosité du clavier
//!   centre-controle luminosite-suivante  100 % → 50 % → éteint (touche Fn+F7)
//!   centre-controle bluetooth            allume / éteint le Bluetooth (touche Fn+F1)
//!   sudo centre-controle memoire         relève une fois la marque et la taille des barrettes
//!   centre-controle --capture F.png      capture de la fenêtre (aperçu)

mod a_propos;
mod notif;
mod raccourcis;
mod theme;
mod touche_g;
mod tray;
mod ui;

use std::process::{Command, ExitCode};

use adw::prelude::*;
use gtk::glib;
use noyau::{clavier, systeme};

const AIDE: &str = include_str!("aide.txt");

fn afficher_etat() {
    let e = systeme::etat(true);
    let nom = systeme::mode(&e.mode).map(|m| m.nom).unwrap_or("?");
    println!("{} {} · {}", systeme::constructeur(), systeme::modele(), systeme::nom_cpu());
    println!("Mode : {nom} (firmware {}, bureau {})", e.firmware, systeme::ppd_actif());
    if let Some(t) = e.temp_cpu {
        println!("  Processeur                         {t} °C");
    }
    if let Some(t) = e.temp_cpu_firmware {
        println!("  Processeur (capteur firmware)      {t} °C");
    }
    if let Some(t) = e.temp_gpu_firmware {
        println!("  Carte graphique (capteur firmware) {t} °C");
    }
    if let Some(t) = e.graphique.temp {
        println!("  {:34} {t} °C", e.graphique.nom);
    }
    for (n, t) in &e.autres {
        println!("  {n:34} {t} °C");
    }
    for v in &e.ventilateurs {
        let boost = v.boost.map(|b| format!(", boost {b} %")).unwrap_or_default();
        println!("  Ventilateur {:22} {} tr/min (max {}){boost}", v.nom, v.tours, v.max);
    }
    if e.turbo_dispo {
        println!("  Turbo processeur : {}", if e.turbo { "oui" } else { "non" });
    }
    let g = &e.graphique;
    match g.conso {
        Some(c) => println!(
            "  Carte graphique : {c:.0} W, limite {:.0} W (normal {:.0}, max {:.0}), {}",
            g.limite, g.defaut, g.max, g.pstate
        ),
        None if g.presente && !g.eveillee => println!("  Carte graphique : en veille (non réveillée)"),
        None => {}
    }
    if g.fabricant == "NVIDIA" {
        println!("  Dynamic Boost (nvidia-powerd) : {}", if g.boost_dynamique { "actif" } else { "éteint" });
    }
    let manque: Vec<&str> = systeme::modes().iter().filter(|m| !e.possible(m.id)).map(|m| m.nom).collect();
    if !manque.is_empty() {
        println!("Demandent la règle système : {}", manque.join(", "));
    }
    for c in &e.conflits {
        println!("Attention : {c}");
    }
    match (clavier::peripherique(), clavier::accessible()) {
        (Some(p), true) => println!("Clavier : {} (micrologiciel {})", p.display(), clavier::version().unwrap_or("?".into())),
        (Some(p), false) => println!("Clavier : {} (pas d'accès : règle udev absente)", p.display()),
        (None, _) => println!("Clavier : contrôleur introuvable"),
    }
}

fn bluetooth() -> String {
    let allume = Command::new("bluetoothctl")
        .arg("show")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("Powered: yes"))
        .unwrap_or(false);
    if !allume {
        let _ = Command::new("rfkill").args(["unblock", "bluetooth"]).status();
    }
    let ok = Command::new("bluetoothctl")
        .args(["power", if allume { "off" } else { "on" }])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let msg = match (ok, allume) {
        (false, _) => "Bluetooth : changement impossible",
        (true, true) => "Bluetooth éteint",
        (true, false) => "Bluetooth allumé",
    };
    notif::notifier("bluetooth", "Centre de contrôle", msg, 0, 2000);
    msg.into()
}

/// Commandes sans fenêtre. Renvoie None si ce n'est pas une commande (on ouvre alors l'application).
fn commande(args: &[String]) -> Option<ExitCode> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = |msg: Result<String, String>| match msg {
        Ok(m) => {
            println!("{m}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Erreur : {e}");
            ExitCode::from(2)
        }
    };
    Some(match a.as_slice() {
        ["etat"] => {
            afficher_etat();
            ExitCode::SUCCESS
        }
        ["etat", "--json"] => {
            println!("{}", serde_json::to_string_pretty(&systeme::etat(true)).unwrap_or_default());
            ExitCode::SUCCESS
        }
        ["materiel"] | ["materiel", "--json"] => {
            println!("{}", serde_json::to_string_pretty(&systeme::materiel()).unwrap_or_default());
            ExitCode::SUCCESS
        }
        ["mode", m] => r(Ok(systeme::regler_mode(m))),
        ["basculer-g"] => r(Ok(notif::basculer_g_avec_bulle())),
        ["boost", c, g] => r(Ok(systeme::regler_boost(&[
            ("fan1".into(), c.parse().unwrap_or(0)),
            ("fan2".into(), g.parse().unwrap_or(0)),
        ]))),
        ["turbo", "on"] => r(Ok(systeme::regler_turbo(true))),
        ["turbo", "off"] => r(Ok(systeme::regler_turbo(false))),
        ["clavier", effet] => r(clavier::appliquer(effet, "000000", "000000", 50)),
        ["clavier", effet, c1] => r(clavier::appliquer(effet, c1, "000000", 50)),
        ["clavier", effet, c1, c2] => r(clavier::appliquer(effet, c1, c2, 50)),
        ["luminosite", p] => r(clavier::luminosite(p.parse().unwrap_or(100))),
        ["luminosite-suivante"] => {
            let m = clavier::luminosite_suivante();
            if let Ok(t) = &m {
                notif::notifier("input-keyboard", "Clavier", t, 0, 1500);
            }
            r(m)
        }
        ["bluetooth"] => r(Ok(bluetooth())),
        ["memoire"] => r(systeme::relever_memoire()),
        ["aide"] | ["--help"] | ["-h"] => {
            print!("{AIDE}");
            ExitCode::SUCCESS
        }
        [] | ["--cache"] | ["--capture", _] => return None,
        _ => {
            eprint!("{AIDE}");
            ExitCode::from(1)
        }
    })
}

fn capturer(fenetre: &adw::ApplicationWindow, fichier: String, app: adw::Application) {
    // laisse le temps aux capteurs d'arriver, puis rend la fenêtre dans une image
    glib::timeout_add_local_once(std::time::Duration::from_millis(1500), {
        let fenetre = fenetre.clone();
        move || {
            let p = gtk::WidgetPaintable::new(Some(&fenetre));
            let (l, h) = (fenetre.width() as f64, fenetre.height() as f64);
            let s = gtk::Snapshot::new();
            p.snapshot(&s, l, h);
            if let (Some(noeud), Some(rendu)) = (s.to_node(), fenetre.native().and_then(|n| n.renderer())) {
                let texture = rendu.render_texture(noeud, None);
                let _ = texture.save_to_png(&fichier);
            }
            app.quit();
        }
    });
}

fn main() -> ExitCode {
    gtk::glib::set_prgname(Some("fr.ialocale.CentreControle"));
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = commande(&args) {
        return code;
    }
    let cache = args.first().is_some_and(|a| a == "--cache");
    let capture = (args.first().map(String::as_str) == Some("--capture")).then(|| args[1].clone());

    let app = adw::Application::builder()
        .application_id("fr.ialocale.CentreControle")
        .flags(if capture.is_some() { gtk::gio::ApplicationFlags::NON_UNIQUE } else { Default::default() })
        .build();
    if app.register(gtk::gio::Cancellable::NONE).is_err() {
        return ExitCode::FAILURE;
    }
    if app.is_remote() {
        // déjà lancé : on montre la fenêtre existante (sauf au démarrage de session)
        if !cache {
            app.activate();
        }
        return ExitCode::SUCCESS;
    }
    let _garde = app.hold(); // reste vivant près de l'horloge, fenêtre fermée
    let premiere = std::cell::Cell::new(true);
    app.connect_activate(move |app| {
        if let Some(f) = app.active_window().or_else(|| app.windows().first().cloned()) {
            f.present();
            return;
        }
        let appli = ui::Appli::construire(app);
        if let Some(f) = &capture {
            if std::env::var("CAPTURE_ONGLET").is_ok_and(|o| o == "clavier") {
                appli.pile.set_visible_child_name("clavier");
            }
            // capture seulement : la fenêtre n'accepte ni clic ni touche (elle s'affiche 1,5 s à l'écran)
            if let Some(c) = appli.fenetre.content() {
                c.set_can_target(false);
                c.set_can_focus(false);
            }
            appli.fenetre.set_focusable(false);
            appli.fenetre.present();
            capturer(&appli.fenetre, f.clone(), app.clone());
            return;
        }
        appli.demarrer_services(app);
        if !(cache && premiere.replace(false)) {
            appli.fenetre.present();
        }
        // garde l'objet vivant aussi longtemps que l'application
        unsafe { app.set_data("appli", appli) };
    });
    if app.run_with_args(&[String::from("centre-controle")]) == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
