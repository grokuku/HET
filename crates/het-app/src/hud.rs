//! Chrome HUD du moteur — la partie **générique** de l'ancien `overlay`.
//!
//! Dessiné **après** le HUD du jeu ([`crate::scene::Scene::hud`]), il complète les
//! libellés que n'importe quel jeu peut réutiliser : barre de touches, moniteur de
//! performances, aide, et les textes d'état (mode, orbite) ancrés à droite des bandes.
//!
//! **Zéro chaîne spécifique à un jeu ici.** Le décor de marque (badge, titre de
//! l'émission, bandeau navette) vit dans la scène (`het-demo::hud::astre_chrome`),
//! tout comme le **fond** des bandes de titre et de navette qu'elle occupe
//! ([`fill_bar`] est public pour ce cas d'usage). Le chrome ne remplit donc **pas**
//! ces deux lignes : il y écrit seulement ses textes, après la scène.
//!
//! Les primitives (`text`, `fill`, `Anchor`) viennent de `het_core::hud` ; seules des
//! chaînes ASCII imprimables sont écrites, comme l'exige le contrat du rendu.

use het_core::hud::{fill, text, Anchor};
use het_core::CellBuffer;

use crate::orbit::Orbit;
use crate::scene::HudContext;

/// Fond des panneaux (`panel` = `C(20,32,46)`).
pub const PANEL: u32 = 0x0014_202E;
/// Fond de la barre d'état (`bar` = `C(28,43,56)`).
pub const BAR: u32 = 0x001C_2B38;
/// Accent menthe (`mint` = `C(125,228,206)`).
pub const MINT: u32 = 0x007D_E4CE;
/// Texte principal (`white` = `C(236,234,217)`).
pub const WHITE: u32 = 0x00EC_EAD9;
/// Texte secondaire (`muted` = `C(177,192,196)`).
pub const MUTED: u32 = 0x00B1_C0C4;
/// Accent ambre (`amber` = `C(255,184,106)`).
pub const AMBER: u32 = 0x00FF_B86A;

/// Lignes de l'écran d'aide (`lines` du C), dans l'ordre.
const HELP_LINES: [&str; 10] = [
    "PILOTAGE",
    "Fleches   Tourner autour de la navette",
    "+ / -     Rapprocher / eloigner",
    "Espace    Pause / reprise",
    "M         ASCII / Braille",
    "Tab       Afficher / masquer le HUD",
    "P         Moniteur de performances",
    "R         Reprendre l'orbite auto",
    "Q         Quitter",
    "H         Fermer l'aide",
];

/// Libellés du moniteur (`labels` du C).
const MONITOR_LABELS: [&str; 2] = ["RENDU", "TERMINAL"];

/// Remplit la ligne `y` sur toute la largeur avec `bg` (aide aux scènes).
///
/// Le moteur n'appelle pas cette fonction sur les lignes 0 et `h - 2` : leur fond
/// appartient à la scène (cf. module docs). Une scène qui veut un bandeau plein largeur
/// l'utilise comme première écriture de sa bande.
pub fn fill_bar(buf: &mut CellBuffer, y: i32, bg: u32) {
    let w = buf.cols();
    fill(buf, 0, y, w, 1, bg);
}

/// Étiquette d'état de l'orbite (`PAUSE` / `ORBITE AUTO` / `ORBITE MANUELLE`).
fn orbit_state(orbit: &Orbit) -> &'static str {
    if orbit.paused {
        "PAUSE"
    } else if orbit.automatic {
        "ORBITE AUTO"
    } else {
        "ORBITE MANUELLE"
    }
}

/// Libellé du mode de résolution (`ASCII` / `BRAILLE`).
fn mode_label(orbit: &Orbit) -> &'static str {
    match orbit.mode {
        het_core::Mode::Ascii => "ASCII",
        het_core::Mode::Braille => "BRAILLE",
    }
}

/// État (à droite de la ligne 0) : `{état}  /  {mode}`, ou le mode seul si étroit.
///
/// N'écrit rien si le HUD est masqué. Le fond de la ligne 0 est à la charge de la
/// scène (cf. module docs).
pub fn top_status(buf: &mut CellBuffer, ctx: &HudContext<'_>) {
    let orbit = ctx.orbit;
    if !orbit.hud {
        return;
    }
    let w = buf.cols();
    if w >= 46 {
        let status = format!("{}  /  {}", orbit_state(orbit), mode_label(orbit));
        text(buf, Anchor::TopRight, 1, 0, &status, MINT, PANEL);
    } else if w >= 15 {
        text(buf, Anchor::TopRight, 1, 0, mode_label(orbit), MINT, PANEL);
    }
}

/// Barre de touches (ligne du bas) : libellés de commandes, pleine largeur.
pub fn key_bar(buf: &mut CellBuffer, ctx: &HudContext<'_>) {
    let orbit = ctx.orbit;
    if !orbit.hud {
        return;
    }
    let w = buf.cols();
    let h = buf.rows();
    if h < 3 {
        return;
    }
    fill(buf, 0, h - 1, w, 1, PANEL);
    let keys = if w >= 86 {
        "Fleches  Orbite   +/-  Zoom   Espace  Pause   M  Rendu   P  Perf"
    } else if w >= 63 {
        "Fleches  Orbite   +/-  Zoom   M  Rendu"
    } else {
        "M Rendu"
    };
    if w >= 21 {
        text(buf, Anchor::BottomLeft, 1, 0, keys, MUTED, PANEL);
    }
    let right = if w >= 41 {
        "H  Aide   Q  Quitter"
    } else {
        "H ?  Q Fin"
    };
    text(buf, Anchor::BottomRight, 1, 0, right, WHITE, PANEL);
}

/// Moniteur d'orbite (ligne `h - 2`, à droite) : `AZ / ALT / DIST`.
///
/// Le **fond** de la bande et son contenu de gauche (badge navette…) sont à la charge
/// de la scène ; ce texte s'y superpose à droite. Mêmes paliers que le C
/// (`w >= 48` et `h >= 20`).
pub fn orbit_status(buf: &mut CellBuffer, ctx: &HudContext<'_>) {
    let orbit = ctx.orbit;
    if !orbit.hud {
        return;
    }
    let w = buf.cols();
    let h = buf.rows();
    if w < 48 || h < 20 {
        return;
    }
    let status = format!(
        "AZ {:03}   ALT {:04.1} m   DIST {:04.1} m",
        orbit.bearing_degrees(),
        f64::from(ctx.eye_y),
        orbit.radius
    );
    text(buf, Anchor::BottomRight, 1, 1, &status, WHITE, BAR);
}

/// Moniteur de performances (panneau en haut à droite) : FPS + `RENDU`/`TERMINAL`.
///
/// Dessiné si `orbit.monitor` et pas `orbit.help` (masquage du C), même si le HUD
/// principal est masqué.
pub fn monitor(buf: &mut CellBuffer, ctx: &HudContext<'_>) {
    let orbit = ctx.orbit;
    let w = buf.cols();
    let h = buf.rows();
    if !orbit.monitor || orbit.help || h < 3 {
        return;
    }
    let width = w.min(23);
    let rows = if h >= 7 && w >= 19 { 3 } else { 1 };
    let values = [orbit.render_ms, orbit.present_ms];
    fill(buf, w - width, 1, width, rows, PANEL);
    let fps = if orbit.fps > 0.0 {
        format!("FPS {:6.1}", orbit.fps)
    } else {
        "FPS    ...".to_string()
    };
    text(buf, Anchor::TopLeft, w - width, 1, &fps, MINT, PANEL);
    for i in 0..(rows.saturating_sub(1) as usize) {
        let line = if orbit.fps > 0.0 {
            format!("{:<8} {:6.2} ms", MONITOR_LABELS[i], values[i])
        } else {
            format!("{:<8}    ... ms", MONITOR_LABELS[i])
        };
        text(
            buf,
            Anchor::TopLeft,
            w - width,
            2 + i as i32,
            &line,
            WHITE,
            PANEL,
        );
    }
}

/// Écran d'aide (panneau centré), si `orbit.help`.
pub fn help(buf: &mut CellBuffer, ctx: &HudContext<'_>) {
    if !ctx.orbit.help {
        return;
    }
    let w = buf.cols();
    let h = buf.rows();
    let width = w.min(44);
    let height = h.min(12);
    let x = (w - width) / 2;
    let y = (h - height) / 2;
    fill(buf, x, y, width, height, PANEL);
    let inset = if width > 5 { 2 } else { 0 };
    let limit = (width - inset).max(0) as usize;
    for (i, line) in HELP_LINES.iter().enumerate() {
        if i >= height as usize {
            break;
        }
        let truncated: String = line.chars().take(limit).collect();
        let fg = if i == 0 { MINT } else { WHITE };
        let row = y + i as i32 + i32::from(height == 12);
        text(buf, Anchor::TopLeft, x + inset, row, &truncated, fg, PANEL);
    }
}

/// Tout le chrome moteur, dans l'ordre de dessin (après le HUD de la scène).
pub fn chrome(buf: &mut CellBuffer, ctx: &HudContext<'_>) {
    top_status(buf, ctx);
    key_bar(buf, ctx);
    orbit_status(buf, ctx);
    monitor(buf, ctx);
    help(buf, ctx);
}

#[cfg(test)]
mod tests {
    // Exception locale et justifiée pour le code de test.
    #![allow(clippy::expect_used)]

    use super::*;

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
    fn top_status_falls_back_on_narrow_screens() {
        let orbit = Orbit::default();
        // Palier `w >= 46` : état + mode.
        let mut buf = buffer(60, 12);
        let c = HudContext {
            orbit: &orbit,
            eye_y: 5.75,
            cols: 60,
            rows: 12,
        };
        top_status(&mut buf, &c);
        assert!(row(&buf, 0).ends_with("ORBITE AUTO  /  BRAILLE "));

        // Palier `15..46` : le mode seul.
        let mut buf = buffer(23, 9);
        let c = HudContext {
            orbit: &orbit,
            eye_y: 5.75,
            cols: 23,
            rows: 9,
        };
        top_status(&mut buf, &c);
        let top = row(&buf, 0);
        assert!(top.ends_with("BRAILLE "), "{top:?}");
        assert!(!top.contains("ORBITE"), "{top:?}");
    }

    #[test]
    fn key_bar_uses_the_small_labels_when_narrow() {
        let orbit = Orbit::default();
        let mut buf = buffer(23, 9);
        let c = HudContext {
            orbit: &orbit,
            eye_y: 5.75,
            cols: 23,
            rows: 9,
        };
        key_bar(&mut buf, &c);
        let bottom = row(&buf, 8);
        assert!(bottom.contains("M Rendu"), "{bottom:?}");
        assert!(bottom.trim_end().ends_with("H ?  Q Fin"), "{bottom:?}");
    }

    #[test]
    fn key_bar_full_layout_at_120x40() {
        let orbit = Orbit::default();
        let mut buf = buffer(120, 40);
        let c = ctx(&orbit, 5.75);
        key_bar(&mut buf, &c);
        let bottom = row(&buf, 39);
        assert!(bottom.contains("Fleches  Orbite"), "{bottom:?}");
        assert!(
            bottom.trim_end().ends_with("H  Aide   Q  Quitter"),
            "{bottom:?}"
        );
    }

    #[test]
    fn orbit_status_reports_az_alt_dist() {
        let orbit = Orbit::default();
        let mut buf = buffer(120, 40);
        let c = ctx(&orbit, orbit.camera(0.5).eye.y);
        orbit_status(&mut buf, &c);
        let line = row(&buf, 38);
        assert!(line.contains("AZ 058"), "{line:?}");
        assert!(line.contains("ALT 05.7 m"), "{line:?}");
        assert!(line.contains("DIST 14.2 m"), "{line:?}");
    }

    #[test]
    fn monitor_and_help_panels_are_drawn() {
        let mut buf = buffer(80, 24);
        let mut o = Orbit {
            monitor: true,
            fps: 61.25,
            render_ms: 4.1,
            present_ms: 0.09,
            ..Orbit::default()
        };
        let c = HudContext {
            orbit: &o,
            eye_y: 5.75,
            cols: 80,
            rows: 24,
        };
        monitor(&mut buf, &c);
        let line = row(&buf, 1);
        assert!(line.contains("FPS   61.2"), "{line:?}");
        assert!(
            row(&buf, 2).contains("RENDU      4.10 ms"),
            "{:?}",
            row(&buf, 2)
        );
        assert!(
            row(&buf, 3).contains("TERMINAL   0.09 ms"),
            "{:?}",
            row(&buf, 3)
        );

        o.help = true;
        // Nouvelle grille : le C repart d'une image fraîchement résolue à chaque frame.
        let mut buf = buffer(80, 24);
        let c = HudContext {
            orbit: &o,
            eye_y: 5.75,
            cols: 80,
            rows: 24,
        };
        help(&mut buf, &c);
        let all: String = (0..24).map(|y| row(&buf, y)).collect::<Vec<_>>().join("\n");
        assert!(all.contains("PILOTAGE"), "{all}");
        assert!(all.contains("Fermer l'aide"), "{all}");

        // L'aide masque le moniteur (condition `monitor && !help` du C).
        let mut buf = buffer(80, 24);
        let c = HudContext {
            orbit: &o,
            eye_y: 5.75,
            cols: 80,
            rows: 24,
        };
        monitor(&mut buf, &c);
        let all: String = (0..24).map(|y| row(&buf, y)).collect::<Vec<_>>().join("");
        assert!(!all.contains("FPS"), "{all}");
    }

    #[test]
    fn hud_can_be_hidden() {
        let buf_orbit = Orbit {
            hud: false,
            ..Orbit::default()
        };
        let mut buf = buffer(60, 18);
        let c = HudContext {
            orbit: &buf_orbit,
            eye_y: 5.75,
            cols: 60,
            rows: 18,
        };
        chrome(&mut buf, &c);
        let all: String = (0..18).map(|y| row(&buf, y)).collect::<Vec<_>>().join("");
        assert!(all.trim().is_empty(), "{all:?}");
    }
}
