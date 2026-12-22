// SPDX-License-Identifier: Apache-2.0
// Écrit par Claude (IA d'Anthropic) sur l'idée de Namtar helioskia. Voir NOTICE.
//! Bulles de notification du bureau (org.freedesktop.Notifications).

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use noyau::systeme;
use serde_json::Value;

/// Bulle de notification ; `remplace` = identifiant d'une bulle à mettre à jour (0 = nouvelle).
pub fn notifier(icone: &str, titre: &str, texte: &str, remplace: u32, duree_ms: i32) -> u32 {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else { return 0 };
    let indices = glib::VariantDict::new(None);
    let args = ("Centre de contrôle", remplace, icone, titre, texte, Vec::<String>::new(), indices.end(), duree_ms).to_variant();
    bus.call_sync(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        Some(&args),
        Some(glib::VariantTy::new("(u)").unwrap()),
        gio::DBusCallFlags::NONE,
        3000,
        gio::Cancellable::NONE,
    )
    .ok()
    .and_then(|r| r.child_value(0).get::<u32>())
    .unwrap_or(0)
}

/// Bascule G-mode ↔ mode précédent, avec une seule bulle qui se met à jour (pour la touche G).
pub fn basculer_g_avec_bulle() -> String {
    let msg = systeme::basculer_g();
    let ancien = systeme::memo("notif_g").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    let id = notifier("fan", "Centre de contrôle", &msg, ancien, 3000);
    if id != 0 {
        systeme::memo_maj("ventilation.json", "notif_g", Value::from(id));
    }
    msg
}
