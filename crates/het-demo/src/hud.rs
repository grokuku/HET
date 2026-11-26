//! HUD propre à la démo Astre — le contenu de marque, dessiné **avant** le chrome
//! moteur ([`het_app::hud`]).
//!
//! Chaînes contractuelles (§G.4) : badge ` ASTRE `, titre « RELAIS 07 », bandeau
//! navette « NX-04 ». Les couleurs reprennent la palette du C via les constantes
//! publiques de [`het_app::hud`].
//!
//! Deux bandes sont peintes ici (fond + texte), le reste est laissé au chrome :
//!
//! - ligne 0 : fond `PANEL`, badge «  ASTRE » et titre à gauche — l'état/mode à droite
//!   est écrit par `het_app::hud::top_status` ;
//! - ligne `h - 2` : fond `BAR`, « NX-04 » (+ « NAVETTE D'ESSAI » si `w >= 72`) à
//!   gauche — `AZ / ALT / DIST` à droite est écrit par `het_app::hud::orbit_status`.

use het_core::hud::{fill, text, Anchor};
use het_core::CellBuffer;

use het_app::hud::{AMBER, BAR, MINT, PANEL, WHITE};
use het_app::HudContext;

/// Dessine le HUD Astre (badge, titre, bandeau navette).
///
/// Ne fait rien si `orbit.hud` est faux — le HUD entier est masqué, chrome compris.
pub fn astre_chrome(buf: &mut CellBuffer, ctx: &HudContext<'_>) {
    let orbit = ctx.orbit;
    if !orbit.hud {
        return;
    }
    let w = buf.cols();
    let h = buf.rows();

    // Barre de titre (ligne 0) : fond + marque à gauche.
    fill(buf, 0, 0, w, 1, PANEL);
    text(buf, Anchor::TopLeft, 0, 0, " ASTRE ", MINT, PANEL);
    if w >= 32 {
        let title = if w >= 63 {
            "RELAIS 07  /  AIRE DE VOL"
        } else {
            "RELAIS 07"
        };
        text(buf, Anchor::TopLeft, 8, 0, title, WHITE, PANEL);
    }

    // Barre d'état de la navette (ligne h-2) : fond + marque à gauche.
    if w >= 48 && h >= 20 {
        fill(buf, 0, h - 2, w, 1, BAR);
        text(buf, Anchor::BottomLeft, 1, 1, "NX-04", AMBER, BAR);
        if w >= 72 {
            text(buf, Anchor::BottomLeft, 8, 1, "NAVETTE D'ESSAI", WHITE, BAR);
        }
    }
}

#[cfg(test)]
mod tests {
    // Exception locale et justifiée pour le code de test.
    #![allow(clippy::expect_used)]

    use super::*;
    use het_app::orbit::Orbit;

    fn row(buf: &CellBuffer, y: i32) -> String {
        buf.row(y)
            .map(|cells| {
                cells
                    .iter()
                    .map(|c| char::from_u32(c.glyph).unwrap_or('?'))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn buffer(cols: i32, rows: i32) -> CellBuffer {
        CellBuffer::new(cols, rows).expect("grille de test")
    }

    fn ctx<'a>(orbit: &'a Orbit, eye_y: f32) -> HudContext<'a> {
        HudContext {
            orbit,
            eye_y,
            cols: 120,
            rows: 40,
        }
    }

    #[test]
    fn title_bar_and_navette_bar_match_the_c_at_120x40() {
        let orbit = Orbit::default();
        let mut buf = buffer(120, 40);
        astre_chrome(&mut buf, &ctx(&orbit, orbit.camera(0.5).eye.y));

        let top = row(&buf, 0);
        assert!(
            top.starts_with(" ASTRE  RELAIS 07  /  AIRE DE VOL"),
            "{top:?}"
        );
        let status = row(&buf, 38);
        assert!(status.contains("NX-04"), "{status:?}");
        assert!(status.contains("NAVETTE D'ESSAI"), "{status:?}");
    }

    #[test]
    fn narrow_terminals_fall_back_to_the_short_title() {
        let orbit = Orbit::default();
        // Palier `w >= 32` sans `w >= 46/63` : titre court, pas de navette (h < 20).
        let mut buf = buffer(40, 12);
        let c = HudContext {
            orbit: &orbit,
            eye_y: 5.75,
            cols: 40,
            rows: 12,
        };
        astre_chrome(&mut buf, &c);
        let top = row(&buf, 0);
        assert!(top.contains("RELAIS 07"), "{top:?}");
        assert!(!top.contains("AIRE DE VOL"), "{top:?}");

        // Palier minimal : ni titre, ni navette.
        let mut buf = buffer(23, 9);
        let c = HudContext {
            orbit: &orbit,
            eye_y: 5.75,
            cols: 23,
            rows: 9,
        };
        astre_chrome(&mut buf, &c);
        let top = row(&buf, 0);
        assert!(top.starts_with(" ASTRE "), "{top:?}");
        assert!(!top.contains("RELAIS"), "{top:?}");
        assert!(!row(&buf, 7).contains("NX-04"), "{:?}", row(&buf, 7));
    }

    #[test]
    fn nothing_is_drawn_when_the_hud_is_hidden() {
        let orbit = Orbit {
            hud: false,
            ..Orbit::default()
        };
        let mut buf = buffer(60, 18);
        let c = HudContext {
            orbit: &orbit,
            eye_y: 5.75,
            cols: 60,
            rows: 18,
        };
        astre_chrome(&mut buf, &c);
        let all: String = (0..18).map(|y| row(&buf, y)).collect::<Vec<_>>().join("");
        assert!(all.trim().is_empty(), "{all:?}");
    }
}
