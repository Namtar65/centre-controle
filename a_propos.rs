// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Fenêtre « À propos » : tout ce qu'un fork peut personnaliser est ici, dans ce seul fichier.
//! La version vient de Cargo.toml (`version` de [workspace.package]) : rien à changer ici.
//!
//! Fork : mets ton nom dans MAINTENEUR, ton site dans SITE, ton suivi de bogues dans BOGUES.
//! La mention « code écrit par une IA » (MENTION_IA) doit rester : c'est la condition du NOTICE.

use adw::prelude::*;

pub const NOM: &str = "Centre de contrôle";
pub const ICONE: &str = "fr.ialocale.CentreControle";
/// Personne ou équipe qui maintient CETTE version (vide = personne).
pub const MAINTENEUR: &str = "";
/// Page du projet (dépôt GitHub, site…), vide si aucune.
pub const SITE: &str = "";
/// Adresse où signaler un problème, vide si aucune.
pub const BOGUES: &str = "";

const IDEE: &str = "Namtar helioskia";
const MENTION_IA: &str = "Ce code a été écrit par Claude, une intelligence artificielle d'Anthropic, sur l'idée et sous la direction de Namtar helioskia. Il n'a pas été écrit à la main par un développeur.";

pub fn montrer(parent: &impl IsA<gtk::Widget>) {
    let d = adw::AboutDialog::builder()
        .application_name(NOM)
        .application_icon(ICONE)
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name(if MAINTENEUR.is_empty() { format!("Idée : {IDEE} · Code : Claude (IA d'Anthropic)") } else { MAINTENEUR.to_string() })
        .comments(format!("Ventilation, modes d'énergie et clavier rétroéclairé pour PC portables sous Linux.\n\n{MENTION_IA}"))
        .license_type(gtk::License::Apache20)
        .build();
    if !SITE.is_empty() {
        d.set_website(SITE);
    }
    if !BOGUES.is_empty() {
        d.set_issue_url(BOGUES);
    }
    d.add_credit_section(Some("Idée et direction"), &[IDEE]);
    d.add_credit_section(Some("Code"), &["Claude, IA d'Anthropic"]);
    if !MAINTENEUR.is_empty() {
        d.add_credit_section(Some("Maintenance"), &[MAINTENEUR]);
    }
    d.present(Some(parent));
}
