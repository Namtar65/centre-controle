// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Apparence : Adwaita (libadwaita) qui suit le système, ou une palette choisie dans l'application.

use gtk::gdk;

use noyau::systeme;

/// (code, nom affiché, couleurs : fond, carte, bord, bouton, texte, doux, accent) ; None = suit le système
pub const THEMES: [(&str, &str, Option<[&str; 7]>); 7] = [
    ("systeme", "Comme le système", None),
    ("noir-vert", "Noir et vert", Some(["#0b0c0e", "#16181b", "#26292e", "#23262b", "#f2f2f2", "#8e939b", "#26a269"])),
    ("noir-bleu", "Noir et bleu", Some(["#0b0c0e", "#16181b", "#26292e", "#23262b", "#f2f2f2", "#8e939b", "#3584e4"])),
    ("noir-violet", "Noir et violet", Some(["#0b0c0e", "#16181b", "#26292e", "#23262b", "#f2f2f2", "#8e939b", "#9141ac"])),
    ("noir-orange", "Noir et orange", Some(["#0b0c0e", "#16181b", "#26292e", "#23262b", "#f2f2f2", "#8e939b", "#e66100"])),
    ("adwaita-sombre", "Adwaita sombre", Some(["#222226", "#2e2e32", "#3a3a3f", "#3a3a3f", "#ffffff", "#9a9a9f", "#3584e4"])),
    ("adwaita-clair", "Adwaita clair", Some(["#fafafb", "#ffffff", "#e0e0e4", "#ebebed", "#1f1f24", "#6c6c72", "#3584e4"])),
];

/// Formes communes : coins très arrondis, grands chiffres.
const BASE: &str = r#"
.carte { border-radius: 24px; padding: 18px 22px; }
.carte > .titre-carte { font-weight: 700; opacity: 0.6; margin-bottom: 6px; }
.temperature { font-size: 34pt; font-weight: 800; }
.temp-ok { color: #57e389; }
.temp-chaud { color: #f8e45c; }
.temp-brulant { color: #ff7b63; }
button.mode { border-radius: 18px; padding: 10px 14px; font-weight: 700; min-height: 26px; }
button.pastille { border-radius: 999px; min-width: 34px; min-height: 34px; padding: 0; border: 2px solid alpha(white, 0.15); }
progressbar > trough, progressbar > trough > progress { min-height: 10px; border-radius: 5px; }
.doux { opacity: 0.65; }
.touche { font-weight: 700; }
button.mode:checked { background: var(--accent-bg-color); color: var(--accent-fg-color); }
button.mode:checked:hover { filter: brightness(1.1); }
"#;

pub fn choisi() -> String {
    let t = systeme::memo("theme").and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    if THEMES.iter().any(|(c, _, _)| *c == t) { t } else { "systeme".into() }
}

pub fn appliquer(fournisseur: &gtk::CssProvider) {
    let code = choisi();
    let gestion = adw::StyleManager::default();
    let palette = THEMES.iter().find(|(c, _, _)| *c == code).and_then(|t| t.2);
    let mut css = BASE.to_string();
    match palette {
        None => gestion.set_color_scheme(adw::ColorScheme::Default),
        Some([fond, carte, bord, bouton, texte, _doux, accent]) => {
            let clair = code == "adwaita-clair";
            gestion.set_color_scheme(if clair { adw::ColorScheme::ForceLight } else { adw::ColorScheme::ForceDark });
            css.push_str(&format!(
                r#"
:root {{
  --window-bg-color: {fond}; --window-fg-color: {texte};
  --view-bg-color: {fond}; --view-fg-color: {texte};
  --headerbar-bg-color: {fond}; --headerbar-fg-color: {texte}; --headerbar-backdrop-color: {fond};
  --card-bg-color: {carte}; --card-fg-color: {texte}; --card-shade-color: {bord};
  --popover-bg-color: {carte}; --popover-fg-color: {texte};
  --dialog-bg-color: {carte}; --dialog-fg-color: {texte};
  --accent-bg-color: {accent}; --accent-color: {accent}; --accent-fg-color: #ffffff;
}}
.carte {{ border: 1px solid {bord}; }}
button.mode:not(:checked):not(.suggested-action) {{ background: {bouton}; }}
"#
            ));
        }
    }
    fournisseur.load_from_string(&css);
}

pub fn installer() -> gtk::CssProvider {
    let f = gtk::CssProvider::new();
    if let Some(ecran) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&ecran, &f, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    appliquer(&f);
    f
}
