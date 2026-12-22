// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Fenêtre du Centre de contrôle (GTK 4 + libadwaita).
//! Les capteurs sont lus dans un fil à part : l'interface ne se fige jamais.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, glib};

use noyau::systeme::{self, Etat};
use noyau::clavier;
use crate::{notif, raccourcis, theme, touche_g, tray};

/// Messages du fil des capteurs et des réglages vers l'interface.
pub enum Retour {
    Etat(Box<Etat>),
    Message(String),
}

/// Lance le fil des capteurs : lecture toutes les secondes (la carte graphique toutes les 2 s,
/// les vérifications lentes toutes les 10 s). `reveil` demande une lecture immédiate.
fn fil_capteurs(envoi: async_channel::Sender<Retour>) -> mpsc::Sender<()> {
    let (reveil, attente) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut tour: u64 = 0;
        let mut lent = systeme::etat(true);
        loop {
            let mut e = systeme::etat(tour % 10 == 0);
            if tour % 10 == 0 {
                lent = e.clone();
            } else {
                e.conflits = lent.conflits.clone();
                e.graphique.boost_dynamique = lent.graphique.boost_dynamique;
            }
            if envoi.send_blocking(Retour::Etat(Box::new(e))).is_err() {
                break;
            }
            tour += 1;
            let _ = attente.recv_timeout(Duration::from_millis(1000));
            while attente.try_recv().is_ok() {}
        }
    });
    reveil
}

struct Widgets {
    t_cpu: gtk::Label,
    t_cpu_detail: gtk::Label,
    t_gpu: gtk::Label,
    t_gpu_detail: gtk::Label,
    barres: HashMap<String, (gtk::ProgressBar, gtk::Label)>,
    gpu: gtk::Label,
    modes: Vec<(&'static str, gtk::ToggleButton)>,
    aide_mode: gtk::Label,
    curseurs: HashMap<String, (gtk::Scale, gtk::Label)>,
    turbo_lab: gtk::Label,
    turbo_btn: gtk::Button,
    turbo_carte: gtk::Box,
    gpu_carte: gtk::Box,
    banniere: adw::Banner,
    autres: gtk::Grid,
    autres_carte: gtk::Box,
}

pub struct Appli {
    pub fenetre: adw::ApplicationWindow,
    pub pile: gtk::Stack,
    toasts: adw::ToastOverlay,
    w: Widgets,
    etat: RefCell<Etat>,
    retour: async_channel::Sender<Retour>,
    reveil: mpsc::Sender<()>,
    mise_a_jour: Cell<bool>, // vrai pendant qu'on recopie l'état dans les widgets
    tray: RefCell<Option<ksni::blocking::Handle<tray::Icone>>>,
    dernier_tray: Cell<(i64, i64, usize)>,
    curseur_touche: Cell<bool>,
}

fn carte(titre: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.add_css_class("card");
    b.add_css_class("carte");
    if !titre.is_empty() {
        let t = gtk::Label::builder().label(titre).xalign(0.0).css_classes(["titre-carte"]).build();
        b.append(&t);
    }
    b
}

fn etiquette(t: &str) -> gtk::Label {
    gtk::Label::builder().label(t).xalign(0.0).build()
}

fn classe_temp(t: i64) -> &'static str {
    if t >= 90 { "temp-brulant" } else if t >= 80 { "temp-chaud" } else { "temp-ok" }
}

fn regler_temp(l: &gtk::Label, t: i64) {
    l.set_label(&format!("{t} °C"));
    for c in ["temp-ok", "temp-chaud", "temp-brulant"] {
        l.remove_css_class(c);
    }
    l.add_css_class(classe_temp(t));
}

/// Exécute un réglage dans un fil à part, puis affiche son message et relit les capteurs.
fn en_fond(app: &Rc<Appli>, travail: impl FnOnce() -> String + Send + 'static) {
    let envoi = app.retour.clone();
    let reveil = app.reveil.clone();
    std::thread::spawn(move || {
        let msg = travail();
        let _ = envoi.send_blocking(Retour::Message(msg));
        let _ = reveil.send(());
    });
}

impl Appli {
    pub fn construire(app: &adw::Application) -> Rc<Appli> {
        let css = theme::installer();
        let (envoi, reception) = async_channel::unbounded::<Retour>();
        let reveil = fil_capteurs(envoi.clone());

        // ---------------------------------------------------------- onglet Ventilation
        let colonnes = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        colonnes.set_margin_top(14);
        colonnes.set_margin_bottom(14);
        colonnes.set_margin_start(16);
        colonnes.set_margin_end(16);
        colonnes.set_homogeneous(true);
        let gauche = gtk::Box::new(gtk::Orientation::Vertical, 12);
        let droite = gtk::Box::new(gtk::Orientation::Vertical, 12);
        colonnes.append(&gauche);
        colonnes.append(&droite);

        let tuile = |titre: &str| {
            let c = carte("");
            let t = gtk::Label::builder().label(titre).xalign(0.5).css_classes(["doux"]).build();
            let v = gtk::Label::builder().label("—").xalign(0.5).css_classes(["temperature"]).build();
            let d = gtk::Label::builder().xalign(0.5).css_classes(["doux"]).build();
            c.set_valign(gtk::Align::Fill);
            c.append(&t);
            c.append(&v);
            c.append(&d);
            c.set_hexpand(true);
            (c, v, d)
        };
        let ligne = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        ligne.set_homogeneous(true);
        let (c1, t_cpu, t_cpu_detail) = tuile("Processeur");
        let (c2, t_gpu, t_gpu_detail) = tuile("Carte graphique");
        let gpu_carte = c2.clone();
        ligne.append(&c1);
        ligne.append(&c2);
        gauche.append(&ligne);

        let boite = carte("Ventilateurs et puissance");
        let grille = gtk::Grid::builder().row_spacing(10).column_spacing(14).build();
        let mut barres = HashMap::new();
        // ventilateurs, carte graphique, modes : tout vient de ce que la machine propose
        let depart = systeme::etat(false);
        let vents: Vec<(String, String)> = depart.ventilateurs.iter().map(|v| (v.id.clone(), v.nom.clone())).collect();
        for (i, (id, nom)) in vents.iter().enumerate() {
            let titre = if nom.starts_with("Ventilateur") { nom.clone() } else { format!("Ventilateur {nom}") };
            grille.attach(&etiquette(&titre), 0, i as i32, 1, 1);
            let b = gtk::ProgressBar::builder().hexpand(true).valign(gtk::Align::Center).build();
            grille.attach(&b, 1, i as i32, 1, 1);
            let l = gtk::Label::builder().xalign(1.0).width_chars(11).build();
            grille.attach(&l, 2, i as i32, 1, 1);
            barres.insert(id.to_string(), (b, l));
        }
        let n = vents.len() as i32;
        let gpu_lab = etiquette("Carte graphique");
        grille.attach(&gpu_lab, 0, n, 1, 1);
        let gpu = gtk::Label::builder().xalign(0.0).wrap(true).build();
        grille.attach(&gpu, 1, n, 2, 1);
        gpu_lab.set_visible(depart.graphique.presente);
        gpu.set_visible(depart.graphique.presente);
        boite.set_visible(!vents.is_empty() || depart.graphique.presente);
        boite.append(&grille);
        gauche.append(&boite);

        let boite = carte("Processeur");
        let turbo_carte = boite.clone();
        turbo_carte.set_visible(depart.turbo_dispo);
        let ligne = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let turbo_lab = gtk::Label::builder().xalign(0.0).hexpand(true).use_markup(true).build();
        let turbo_btn = gtk::Button::with_label("…");
        turbo_btn.add_css_class("mode");
        ligne.append(&turbo_lab);
        ligne.append(&turbo_btn);
        boite.append(&ligne);
        gauche.append(&boite);

        let autres_carte = carte("Autres capteurs");
        let autres = gtk::Grid::builder().row_spacing(6).column_spacing(14).column_homogeneous(true).build();
        autres_carte.append(&autres);
        autres_carte.set_visible(false);

        let boite = carte("Mode");
        let grille = gtk::Grid::builder().row_spacing(8).column_spacing(8).column_homogeneous(true).build();
        let mut modes = Vec::new();
        let mut premier: Option<gtk::ToggleButton> = None;
        for (i, m) in systeme::modes().iter().enumerate() {
            let b = gtk::ToggleButton::builder().label(m.nom).tooltip_text(m.aide).css_classes(["mode"]).build();
            match &premier {
                Some(p) => b.set_group(Some(p)),
                None => premier = Some(b.clone()),
            }
            grille.attach(&b, (i % 3) as i32, (i / 3) as i32, 1, 1);
            modes.push((m.id, b));
        }
        boite.append(&grille);
        let aide_mode = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["doux"]).build();
        boite.append(&aide_mode);
        droite.append(&boite);

        boite.set_visible(!systeme::modes().is_empty());
        let boite = carte("Boost des ventilateurs (mode manuel)");
        let boost_carte = boite.clone();
        boost_carte.set_visible(depart.ventilateurs.iter().any(|v| v.boost.is_some()));
        let grille = gtk::Grid::builder().row_spacing(6).column_spacing(12).build();
        let mut curseurs = HashMap::new();
        for (i, v) in depart.ventilateurs.iter().filter(|v| v.boost.is_some()).enumerate() {
            let (id, nom) = (&v.id, &v.nom);
            grille.attach(&etiquette(nom), 0, i as i32, 1, 1);
            let s = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 5.0);
            s.set_hexpand(true);
            s.set_draw_value(false);
            grille.attach(&s, 1, i as i32, 1, 1);
            let l = gtk::Label::builder().label("0 %").width_chars(5).xalign(1.0).build();
            grille.attach(&l, 2, i as i32, 1, 1);
            curseurs.insert(id.to_string(), (s, l));
        }
        boite.append(&grille);
        droite.append(&boite);
        droite.append(&autres_carte);

        // ---------------------------------------------------------- fenêtre
        let pile = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).build();
        pile.add_titled(&colonnes, Some("ventilation"), "Ventilation");
        let page_clavier = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).build();
        pile.add_titled(&page_clavier, Some("clavier"), "Clavier");

        let entete = adw::HeaderBar::new();
        // onglets en texte seul (GTK de base) : marche partout, Ubuntu 24.04, Debian 13… sans libadwaita récente
        let onglets = gtk::StackSwitcher::builder().stack(&pile).build();
        if clavier::peripherique().is_none() {
            // pas de clavier Alienware AW-ELC : pas d'onglet Clavier
            if let Some(p) = pile.child_by_name("clavier") {
                pile.page(&p).set_visible(false);
            }
        }
        entete.set_title_widget(Some(&onglets));
        let noms: Vec<&str> = theme::THEMES.iter().map(|t| t.1).collect();
        let choix_theme = gtk::DropDown::from_strings(&noms);
        choix_theme.set_tooltip_text(Some("Couleurs de l'application"));
        let code = theme::choisi();
        choix_theme.set_selected(theme::THEMES.iter().position(|t| t.0 == code).unwrap_or(0) as u32);
        entete.pack_end(&choix_theme);
        // ☰ « À propos » : version et crédits
        let menu = gtk::gio::Menu::new();
        menu.append(Some("À propos"), Some("app.a-propos"));
        let bouton_menu = gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).tooltip_text("Menu").build();
        entete.pack_end(&bouton_menu);
        let action = gtk::gio::SimpleAction::new("a-propos", None);
        action.connect_activate(glib::clone!(#[weak] app, move |_, _| {
            if let Some(f) = app.active_window() {
                crate::a_propos::montrer(&f);
            }
        }));
        app.add_action(&action);

        let banniere = adw::Banner::new("");
        let vue = adw::ToolbarView::new();
        vue.add_top_bar(&entete);
        vue.add_top_bar(&banniere);
        vue.set_content(Some(&pile));
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&vue));

        let fenetre = adw::ApplicationWindow::builder()
            .application(app)
            .title("Centre de contrôle")
            .icon_name("fr.ialocale.CentreControle")
            .default_width(1180)
            .default_height(600)
            .hide_on_close(true)
            .content(&toasts)
            .build();

        let a = Rc::new(Appli {
            fenetre,
            pile: pile.clone(),
            toasts,
            w: Widgets {
                t_cpu,
                t_cpu_detail,
                t_gpu,
                t_gpu_detail,
                barres,
                gpu,
                modes,
                aide_mode,
                curseurs,
                turbo_lab,
                turbo_btn,
                turbo_carte,
                gpu_carte,
                banniere,
                autres,
                autres_carte,
            },
            etat: RefCell::new(Etat::default()),
            retour: envoi,
            reveil,
            mise_a_jour: Cell::new(false),
            tray: RefCell::new(None),
            dernier_tray: Cell::new((-1, -1, usize::MAX)),
            curseur_touche: Cell::new(false),
        });

        // ---------------------------------------------------------- signaux
        for (id, b) in &a.w.modes {
            let (id, app2) = (*id, a.clone());
            b.connect_toggled(move |b| {
                if b.is_active() && !app2.mise_a_jour.get() && app2.etat.borrow().mode != id {
                    en_fond(&app2, move || systeme::regler_mode(id));
                }
            });
        }
        {
            let app2 = a.clone();
            a.w.turbo_btn.connect_clicked(move |_| {
                let actif = !app2.etat.borrow().turbo;
                en_fond(&app2, move || systeme::regler_turbo(actif));
            });
        }
        // boost : appliqué 400 ms après le dernier mouvement du curseur
        let minuteur: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        for (_, (s, l)) in &a.w.curseurs {
            let (app2, l, minuteur) = (a.clone(), l.clone(), minuteur.clone());
            s.connect_value_changed(move |s| {
                l.set_label(&format!("{} %", s.value().round() as i64));
                if app2.mise_a_jour.get() {
                    return;
                }
                app2.curseur_touche.set(true);
                if let Some(id) = minuteur.borrow_mut().take() {
                    id.remove();
                }
                let (app3, m2) = (app2.clone(), minuteur.clone());
                *minuteur.borrow_mut() = Some(glib::timeout_add_local_once(Duration::from_millis(400), move || {
                    m2.borrow_mut().take();
                    let valeurs: Vec<(String, i64)> =
                        app3.w.curseurs.iter().map(|(id, (s, _))| (id.clone(), s.value().round() as i64)).collect();
                    let app4 = app3.clone();
                    en_fond(&app3, move || systeme::regler_boost(&valeurs));
                    glib::timeout_add_local_once(Duration::from_millis(1500), move || app4.curseur_touche.set(false));
                }));
            });
        }
        {
            let css = css.clone();
            choix_theme.connect_selected_notify(move |d| {
                let code = theme::THEMES[d.selected() as usize].0;
                systeme::memo_maj("ventilation.json", "theme", code.into());
                theme::appliquer(&css);
            });
        }

        page_clavier.set_child(Some(&onglet_clavier(&a)));

        // ---------------------------------------------------------- retours du fil
        {
            let app2 = a.clone();
            glib::spawn_future_local(async move {
                while let Ok(r) = reception.recv().await {
                    match r {
                        Retour::Etat(e) => app2.afficher(*e),
                        Retour::Message(m) => app2.annoncer(&m),
                    }
                }
            });
        }
        a
    }

    pub fn annoncer(&self, m: &str) {
        let t = adw::Toast::new(m);
        t.set_timeout(4);
        self.toasts.add_toast(t);
    }

    pub fn relire(&self) {
        let _ = self.reveil.send(());
    }

    pub fn regler_mode(self: &Rc<Self>, id: &'static str) {
        en_fond(self, move || systeme::regler_mode(id));
    }

    fn afficher(&self, e: Etat) {
        self.mise_a_jour.set(true);
        let w = &self.w;
        let (tc, tg) = (e.temp_processeur(), e.temp_graphique());
        regler_temp(&w.t_cpu, tc);
        if w.t_cpu_detail.label().is_empty() {
            w.t_cpu_detail.set_label(&systeme::nom_cpu());
        }
        regler_temp(&w.t_gpu, tg);
        let nom = &e.graphique.nom;
        w.t_gpu_detail.set_label(&if e.graphique.temp.is_some() || e.graphique.eveillee { nom.clone() } else { format!("{nom} · en veille") });
        w.gpu_carte.set_visible(e.graphique.presente);
        w.turbo_carte.set_visible(e.turbo_dispo);
        for v in &e.ventilateurs {
            if let Some((b, l)) = w.barres.get(&v.id) {
                // maximum inconnu : on prend 6000 tr/min, ordre de grandeur courant
                let max = if v.max > 0 { v.max } else { 6000 }.max(v.tours).max(1);
                b.set_fraction(v.tours as f64 / max as f64);
                l.set_label(&format!("{} tr/min", v.tours));
            }
            if let Some((s, l)) = w.curseurs.get(&v.id) {
                if !self.curseur_touche.get() {
                    let b = v.boost.unwrap_or(0);
                    s.set_value(b as f64);
                    l.set_label(&format!("{b} %"));
                }
                s.set_sensitive(e.ecriture_boost);
            }
        }
        let g = &e.graphique;
        w.gpu.set_label(&match g.conso {
            Some(c) if g.fabricant == "NVIDIA" => format!(
                "{c:.0} W, limite {:.0} W (normal {:.0} W) · {} · Dynamic Boost {}",
                g.limite,
                g.defaut,
                g.pstate,
                if g.boost_dynamique { "actif" } else { "éteint" }
            ),
            Some(c) if g.limite > 0.0 => format!("{c:.0} W, limite {:.0} W", g.limite),
            Some(c) => format!("{c:.0} W"),
            None if g.eveillee => "pas de mesure de puissance pour cette carte".into(),
            None => "en veille".into(),
        });
        for (id, b) in &w.modes {
            b.set_active(*id == e.mode);
            b.set_sensitive(e.possible(id));
        }
        let manque: Vec<&str> = systeme::modes().iter().filter(|m| !e.possible(m.id)).map(|m| m.nom).collect();
        let mut aide = systeme::mode(&e.mode).map(|m| m.aide.to_string()).unwrap_or_default();
        if !manque.is_empty() {
            aide.push_str(&format!("\n{} : règle système à installer une fois.", manque.join(", ")));
        }
        w.aide_mode.set_label(&aide);
        w.turbo_lab.set_markup(&format!("Turbo : <b>{}</b>", if e.turbo { "activé" } else { "désactivé" }));
        w.turbo_btn.set_label(if e.turbo { "Désactiver" } else { "Activer" });
        w.turbo_btn.set_sensitive(e.turbo_ecriture);
        let alertes: Vec<String> = e.conflits.iter().map(|c| format!("⚠ {c}")).collect();
        w.banniere.set_title(&glib::markup_escape_text(&alertes.join("  ·  ")));
        w.banniere.set_revealed(!alertes.is_empty());

        let mode_i = systeme::modes().iter().position(|m| m.id == e.mode).unwrap_or(usize::MAX);
        if self.dernier_tray.get() != (tc, tg, mode_i) {
            self.dernier_tray.set((tc, tg, mode_i));
            if let Some(h) = self.tray.borrow().as_ref() {
                let (mode, possibles) = (e.mode.clone(), systeme::modes().iter().map(|m| e.possible(m.id)).collect());
                h.update(move |t| {
                    t.temp = tc;
                    t.temp_gpu = tg;
                    t.mode = mode;
                    t.possibles = possibles;
                });
            }
        }
        // autres capteurs : grille de « nom … °C », reconstruite seulement si la liste change
        let noms_avant: Vec<String> = self.etat.borrow().autres.iter().map(|(n, _)| n.clone()).collect();
        let noms: Vec<String> = e.autres.iter().map(|(n, _)| n.clone()).collect();
        if noms != noms_avant || w.autres.first_child().is_none() {
            while let Some(c) = w.autres.first_child() {
                w.autres.remove(&c);
            }
            for (i, (n, _)) in e.autres.iter().enumerate() {
                let l = gtk::Label::builder().label(n.as_str()).xalign(0.0).css_classes(["doux"]).build();
                let v = gtk::Label::builder().xalign(1.0).build();
                let ligne = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                l.set_hexpand(true);
                ligne.append(&l);
                ligne.append(&v);
                w.autres.attach(&ligne, (i % 2) as i32, (i / 2) as i32, 1, 1);
            }
        }
        let mut enfant = w.autres.first_child();
        for (_, t) in &e.autres {
            if let Some(ligne) = enfant.clone() {
                if let Some(v) = ligne.last_child().and_downcast::<gtk::Label>() {
                    v.set_label(&format!("{t} °C"));
                }
                enfant = ligne.next_sibling();
            }
        }
        w.autres_carte.set_visible(!e.autres.is_empty());
        *self.etat.borrow_mut() = e;
        self.mise_a_jour.set(false);
    }

    /// Icône près de l'horloge et touche G.
    pub fn demarrer_services(self: &Rc<Self>, app: &adw::Application) {
        let (envoi, reception) = async_channel::unbounded::<tray::Demande>();
        let icone = tray::Icone { temp: 0, temp_gpu: 0, mode: String::new(), possibles: vec![], envoi: envoi.clone() };
        use ksni::blocking::TrayMethods;
        match icone.spawn() {
            Ok(h) => *self.tray.borrow_mut() = Some(h),
            Err(e) => eprintln!("icône près de l'horloge indisponible : {e}"),
        }
        let (app2, gtkapp) = (self.clone(), app.clone());
        glib::spawn_future_local(async move {
            while let Ok(d) = reception.recv().await {
                match d {
                    tray::Demande::Basculer => {
                        if app2.fenetre.is_visible() { app2.fenetre.set_visible(false) } else { app2.fenetre.present() }
                    }
                    tray::Demande::Montrer => app2.fenetre.present(),
                    tray::Demande::Mode(id) => app2.regler_mode(id),
                    tray::Demande::Quitter => gtkapp.quit(),
                }
            }
        });
        // la touche G passe par le fil principal pour ne lancer qu'un basculement à la fois
        let (envoi_g, reception_g) = async_channel::unbounded::<()>();
        if touche_g::ecouter(move || {
            let _ = envoi_g.send_blocking(());
        }) {
            let app3 = self.clone();
            glib::spawn_future_local(async move {
                let occupe = Rc::new(Cell::new(false));
                while reception_g.recv().await.is_ok() {
                    if occupe.get() {
                        continue;
                    }
                    occupe.set(true);
                    let (fini_envoi, fini) = async_channel::bounded::<String>(1);
                    std::thread::spawn(move || {
                        let _ = fini_envoi.send_blocking(notif::basculer_g_avec_bulle());
                    });
                    let _ = fini.recv().await;
                    occupe.set(false);
                    app3.relire();
                }
            });
        }
    }
}

// ------------------------------------------------------------------ onglet Clavier

const PASTILLES: [&str; 10] =
    ["#26a269", "#2ec27e", "#3584e4", "#1c71d8", "#9141ac", "#e01b24", "#e66100", "#f6d32d", "#ffffff", "#00ffff"];

fn rgba(hex: &str) -> gdk::RGBA {
    gdk::RGBA::parse(format!("#{}", hex.trim_start_matches('#'))).unwrap_or(gdk::RGBA::GREEN)
}

fn hex(c: &gdk::RGBA) -> String {
    format!(
        "{:02x}{:02x}{:02x}",
        (c.red() * 255.0).round() as u8,
        (c.green() * 255.0).round() as u8,
        (c.blue() * 255.0).round() as u8
    )
}

fn onglet_clavier(a: &Rc<Appli>) -> gtk::Widget {
    let colonnes = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    colonnes.set_margin_top(14);
    colonnes.set_margin_bottom(14);
    colonnes.set_margin_start(16);
    colonnes.set_margin_end(16);
    colonnes.set_homogeneous(true);
    let memo = systeme::memo_fichier(clavier::MEMO);
    let texte = |k: &str, d: &str| memo.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string();
    let nombre = |k: &str, d: f64| memo.get(k).and_then(|v| v.as_f64()).unwrap_or(d);

    // ---------------------------------------------------------- éclairage
    let boite = carte("Éclairage du clavier");
    boite.set_valign(gtk::Align::Start);
    let ligne = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    ligne.append(&etiquette("Effet"));
    let noms: Vec<&str> = clavier::EFFETS.iter().map(|e| e.0).collect();
    let effet = gtk::DropDown::from_strings(&noms);
    effet.set_hexpand(true);
    let code = texte("effet", "statique");
    effet.set_selected(clavier::EFFETS.iter().position(|e| e.1 == code).unwrap_or(0) as u32);
    ligne.append(&effet);
    boite.append(&ligne);

    boite.append(&etiquette("Couleur"));
    let grille = gtk::Grid::builder().row_spacing(8).column_spacing(8).build();
    boite.append(&grille);

    let dialogue = gtk::ColorDialog::builder().title("Couleur du clavier").with_alpha(false).build();
    let couleurs = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let c1 = gtk::ColorDialogButton::new(Some(dialogue.clone()));
    c1.set_rgba(&rgba(&texte("couleur1", "00ff00")));
    let c2 = gtk::ColorDialogButton::new(Some(dialogue));
    c2.set_rgba(&rgba(&texte("couleur2", "3584e4")));
    couleurs.append(&etiquette("Couleur 1"));
    couleurs.append(&c1);
    let lab2 = etiquette("Couleur 2");
    couleurs.append(&lab2);
    couleurs.append(&c2);
    boite.append(&couleurs);

    let g2 = gtk::Grid::builder().row_spacing(6).column_spacing(12).build();
    g2.attach(&etiquette("Vitesse"), 0, 0, 1, 1);
    let vitesse = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 5.0);
    vitesse.set_hexpand(true);
    vitesse.set_draw_value(false);
    vitesse.set_value(nombre("vitesse", 50.0));
    g2.attach(&vitesse, 1, 0, 2, 1);
    g2.attach(&etiquette("Luminosité"), 0, 1, 1, 1);
    let lumi = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 10.0);
    lumi.set_hexpand(true);
    lumi.set_draw_value(false);
    lumi.set_value(nombre("luminosite", 100.0));
    g2.attach(&lumi, 1, 1, 1, 1);
    let lumi_lab = gtk::Label::builder().label(format!("{} %", lumi.value() as i64)).width_chars(5).xalign(1.0).build();
    g2.attach(&lumi_lab, 2, 1, 1, 1);
    boite.append(&g2);

    let appliquer = gtk::Button::builder().label("Appliquer").css_classes(["suggested-action", "mode"]).halign(gtk::Align::Start).build();
    boite.append(&appliquer);
    let aide = gtk::Label::builder()
        .label(if clavier::accessible() {
            "L'effet est enregistré dans le clavier lui-même : il reste après un redémarrage, sans programme lancé. \
             Sur batterie, la couleur est à moitié moins forte ; en veille, le clavier s'éteint."
        } else {
            "Le contrôleur du clavier n'est pas accessible : installe la règle système du Centre de contrôle \
             (systeme/72-ia-ventilation.rules)."
        })
        .wrap(true)
        .xalign(0.0)
        .css_classes(["doux"])
        .build();
    boite.append(&aide);
    colonnes.append(&boite);

    // application de l'effet, dans un fil à part (le contrôleur met ~100 ms à tout enregistrer)
    let lancer: Rc<dyn Fn()> = {
        let (a, effet, c1, c2, vitesse) = (a.clone(), effet.clone(), c1.clone(), c2.clone(), vitesse.clone());
        Rc::new(move || {
            let code = clavier::EFFETS[effet.selected() as usize].1;
            let (h1, h2, v) = (hex(&c1.rgba()), hex(&c2.rgba()), vitesse.value() as u8);
            en_fond(&a, move || clavier::appliquer(code, &h1, &h2, v).unwrap_or_else(|e| format!("Clavier : {e}")));
        })
    };
    let maj_couleurs = {
        let (effet, c1, c2, lab2) = (effet.clone(), c1.clone(), c2.clone(), lab2.clone());
        move || {
            let n = clavier::EFFETS[effet.selected() as usize].2;
            c1.set_sensitive(n >= 1);
            c2.set_sensitive(n == 2);
            lab2.set_sensitive(n == 2);
        }
    };
    maj_couleurs();
    effet.connect_selected_notify(move |_| maj_couleurs());
    for (i, c) in PASTILLES.iter().enumerate() {
        let b = gtk::Button::builder().tooltip_text(*c).css_classes(["pastille"]).build();
        let fournisseur = gtk::CssProvider::new();
        fournisseur.load_from_string(&format!("button {{ background: {c}; }}"));
        #[allow(deprecated)]
        b.style_context().add_provider(&fournisseur, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        let (c1, effet, lancer, c) = (c1.clone(), effet.clone(), lancer.clone(), *c);
        b.connect_clicked(move |_| {
            c1.set_rgba(&rgba(c));
            if effet.selected() <= 1 {
                lancer();
            }
        });
        grille.attach(&b, (i % 5) as i32, (i / 5) as i32, 1, 1);
    }
    {
        let lancer = lancer.clone();
        appliquer.connect_clicked(move |_| lancer());
    }
    {
        let (a, minuteur) = (a.clone(), Rc::new(RefCell::new(None::<glib::SourceId>)));
        lumi.connect_value_changed(move |s| {
            lumi_lab.set_label(&format!("{} %", s.value().round() as i64));
            if let Some(id) = minuteur.borrow_mut().take() {
                id.remove();
            }
            let (a2, v, m2) = (a.clone(), s.value().round() as u8, minuteur.clone());
            *minuteur.borrow_mut() = Some(glib::timeout_add_local_once(Duration::from_millis(250), move || {
                m2.borrow_mut().take();
                en_fond(&a2, move || clavier::luminosite(v).unwrap_or_else(|e| format!("Clavier : {e}")));
            }));
        });
    }

    // ---------------------------------------------------------- raccourcis
    let boite = carte("Raccourcis clavier");
    boite.set_valign(gtk::Align::Start);
    let grille = gtk::Grid::builder().row_spacing(10).column_spacing(12).build();
    boite.append(&grille);
    let aide = gtk::Label::builder()
        .label("Les raccourcis marchent partout dans KDE, même fenêtre fermée. La touche G (Fn + F9) est gérée directement par le Centre de contrôle.")
        .wrap(true)
        .xalign(0.0)
        .css_classes(["doux"])
        .build();
    boite.append(&aide);
    colonnes.append(&boite);
    raccourcis::assurer_fichiers();
    remplir_raccourcis(a, &grille);
    colonnes.upcast()
}

/// Lit les raccourcis dans un fil à part (D-Bus), puis remplit la grille.
fn remplir_raccourcis(a: &Rc<Appli>, grille: &gtk::Grid) {
    let (envoi, reception) = async_channel::bounded::<Vec<Vec<i32>>>(1);
    std::thread::spawn(move || {
        let _ = envoi.send_blocking(raccourcis::ACTIONS.iter().map(raccourcis::lire).collect());
    });
    let (a, grille) = (a.clone(), grille.clone());
    glib::spawn_future_local(async move {
        let Ok(touches) = reception.recv().await else { return };
        while let Some(enfant) = grille.first_child() {
            grille.remove(&enfant);
        }
        for (i, (action, codes)) in raccourcis::ACTIONS.iter().zip(touches).enumerate() {
            let i = i as i32;
            grille.attach(&gtk::Label::builder().label(action.nom).xalign(0.0).hexpand(true).build(), 0, i, 1, 1);
            let t = gtk::Label::builder().xalign(0.0).build();
            if codes.is_empty() {
                t.set_label("aucune touche");
                t.add_css_class("doux");
            } else {
                t.set_label(&codes.iter().map(|c| raccourcis::texte(*c)).collect::<Vec<_>>().join(" ou "));
                t.add_css_class("touche");
            }
            grille.attach(&t, 1, i, 1, 1);
            let changer = gtk::Button::builder().label("Changer…").css_classes(["mode"]).build();
            let effacer = gtk::Button::builder().label("Effacer").css_classes(["mode"]).sensitive(!codes.is_empty()).build();
            {
                let (a, grille) = (a.clone(), grille.clone());
                changer.connect_clicked(move |_| demander_touche(&a, &grille, action));
            }
            {
                let (a, grille) = (a.clone(), grille.clone());
                effacer.connect_clicked(move |_| {
                    raccourcis::regler(action, &[]);
                    remplir_raccourcis(&a, &grille);
                });
            }
            grille.attach(&changer, 2, i, 1, 1);
            grille.attach(&effacer, 3, i, 1, 1);
        }
    });
}

fn demander_touche(a: &Rc<Appli>, grille: &gtk::Grid, action: &'static raccourcis::Action) {
    let d = adw::AlertDialog::new(Some("Choisir une touche"), Some(&format!("Appuie sur la touche ou la combinaison pour « {} ».", action.nom)));
    d.add_response("annuler", "Annuler");
    let touche = gtk::Label::builder().label("…").css_classes(["title-2"]).build();
    d.set_extra_child(Some(&touche));
    let capture = gtk::EventControllerKey::new();
    capture.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (a2, grille2, d2) = (a.clone(), grille.clone(), d.clone());
    capture.connect_key_pressed(move |_, kv, _, mods| {
        // une touche de modification seule ne suffit pas : on attend la touche principale
        if matches!(gtk::glib::translate::IntoGlib::into_glib(kv), 0xffe1..=0xffee | 0xfe03) {
            return glib::Propagation::Stop;
        }
        if let Some(code) = raccourcis::vers_qt(kv, mods & gtk::accelerator_get_default_mod_mask()) {
            raccourcis::regler(action, &[code]);
            a2.annoncer(&format!("« {} » : {}", action.nom, raccourcis::texte(code)));
            remplir_raccourcis(&a2, &grille2);
            d2.close();
        }
        glib::Propagation::Stop
    });
    d.add_controller(capture);
    d.present(Some(&a.fenetre));
}
