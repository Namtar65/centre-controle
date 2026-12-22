// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Icône près de l'horloge (StatusNotifierItem de KDE) : la température du processeur sur une pastille,
//! clic = ouvrir/cacher la fenêtre, menu = choisir le mode.

use gtk::cairo;

use noyau::systeme;

/// Ce que l'icône demande à l'application (envoyé par un canal, traité dans le fil de GTK).
pub enum Demande {
    Basculer,
    Montrer,
    Mode(&'static str),
    Quitter,
}

pub struct Icone {
    pub temp: i64,
    pub temp_gpu: i64,
    pub mode: String,
    pub possibles: Vec<bool>,
    pub envoi: async_channel::Sender<Demande>,
}

pub fn couleur_temp(t: i64) -> (f64, f64, f64) {
    // couleurs Adwaita : erreur, attention, succès
    if t >= 90 {
        (1.0, 0.482, 0.388)
    } else if t >= 80 {
        (0.973, 0.894, 0.361)
    } else {
        (0.341, 0.890, 0.537)
    }
}

fn pastille(t: i64, taille: i32) -> Option<ksni::Icon> {
    let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, taille, taille).ok()?;
    {
        let cr = cairo::Context::new(&s).ok()?;
        let (r, v, b) = couleur_temp(t);
        let z = taille as f64;
        let (m, rayon) = (z * 0.03, z * 0.22);
        cr.new_sub_path();
        cr.arc(z - m - rayon, m + rayon, rayon, -std::f64::consts::FRAC_PI_2, 0.0);
        cr.arc(z - m - rayon, z - m - rayon, rayon, 0.0, std::f64::consts::FRAC_PI_2);
        cr.arc(m + rayon, z - m - rayon, rayon, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
        cr.arc(m + rayon, m + rayon, rayon, std::f64::consts::PI, 1.5 * std::f64::consts::PI);
        cr.close_path();
        cr.set_source_rgb(r, v, b);
        cr.fill().ok()?;
        cr.set_source_rgb(0.05, 0.07, 0.09);
        cr.select_font_face("Adwaita Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
        cr.set_font_size(z * 0.56);
        let texte = t.to_string();
        let ext = cr.text_extents(&texte).ok()?;
        cr.move_to((z - ext.width()) / 2.0 - ext.x_bearing(), (z - ext.height()) / 2.0 - ext.y_bearing());
        cr.show_text(&texte).ok()?;
    }
    s.flush();
    let stride = s.stride() as usize;
    let donnees = s.data().ok()?;
    let mut argb = Vec::with_capacity((taille * taille * 4) as usize);
    for y in 0..taille as usize {
        for x in 0..taille as usize {
            // cairo : BGRA en mémoire (petit-boutiste) → ksni : ARGB dans l'ordre réseau
            let p = &donnees[y * stride + x * 4..y * stride + x * 4 + 4];
            argb.extend_from_slice(&[p[3], p[2], p[1], p[0]]);
        }
    }
    Some(ksni::Icon { width: taille, height: taille, data: argb })
}

impl ksni::Tray for Icone {
    fn id(&self) -> String {
        "centre-controle".into()
    }
    fn title(&self) -> String {
        "Centre de contrôle".into()
    }
    fn category(&self) -> ksni::Category {
        ksni::Category::Hardware
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        [22, 32, 64].into_iter().filter_map(|z| pastille(self.temp, z)).collect()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        let nom = systeme::modes().iter().find(|m| m.id == self.mode).map(|m| m.nom).unwrap_or("?");
        ksni::ToolTip {
            title: "Centre de contrôle".into(),
            description: format!("Processeur {} °C · Carte graphique {} °C\nMode : {nom}", self.temp, self.temp_gpu),
            ..Default::default()
        }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.envoi.try_send(Demande::Basculer);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let mut v: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: "Ouvrir le Centre de contrôle".into(),
                activate: Box::new(|t: &mut Self| {
                    let _ = t.envoi.try_send(Demande::Montrer);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
        ];
        let choisi = systeme::modes().iter().position(|m| m.id == self.mode).unwrap_or(usize::MAX);
        v.push(
            RadioGroup {
                selected: choisi,
                select: Box::new(|t: &mut Self, i: usize| {
                    let _ = t.envoi.try_send(Demande::Mode(systeme::modes()[i].id));
                }),
                options: systeme::modes()
                    .iter()
                    .enumerate()
                    .map(|(i, m)| RadioItem {
                        label: m.nom.into(),
                        enabled: self.possibles.get(i).copied().unwrap_or(true),
                        ..Default::default()
                    })
                    .collect(),
            }
            .into(),
        );
        v.push(MenuItem::Separator);
        v.push(
            StandardItem {
                label: "Quitter".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|t: &mut Self| {
                    let _ = t.envoi.try_send(Demande::Quitter);
                }),
                ..Default::default()
            }
            .into(),
        );
        v
    }
}
