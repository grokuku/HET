//! Cœur de `het-probe` : image de test et rastérisation vers un [`CellBuffer`].
//!
//! Tout est **pur** (pas d'E/S, pas d'horloge globale) pour être testable :
//! on passe le temps `t` en argument. Trois modes de rastérisation :
//!
//! | Mode | Cellule       | Glyphe        | Logique → cellules          |
//! | ----- | ------------- | ------------- | --------------------------- |
//! | A     | 1 px = 1 cel  | `' '` (fond)  | `(cols, rows)`              |
//! | B     | 1 px = ½ cel. | `▀` (U+2580)  | `(cols, rows * 2)`          |
//! | C     | 1 px = 1 point| `U+2800+bits` | `(cols * 2, rows * 4)`      |
//!
//! L'image de test (« trame ») est dessinée dans l'espace logique du mode courant :
//! damier noir/orange 1×1 partout en fond ; un « panneau de réglage » à droite
//! (grille de traits fins 1 px tous les 3 px, diagonale 1 px, cercle ~20 px) pour
//! juger la netteté ; un rectangle magenta défilant à 20 px/s ; une bande de
//! dégradés R/V/B/gris en bas ; et une dernière ligne de cellules réservée au HUD.

use std::fmt::Write as _;

use het_core::hud;
use het_core::resolve::{BRAILLE_BASE, BRAILLE_DOTS};
use het_core::{Cell, CellBuffer};

/// Fond du damier : noir.
pub const CHECKER_BLACK: u32 = 0x0000_0000;
/// Motif du damier : orange saturé.
pub const CHECKER_ORANGE: u32 = 0x00FF_8C00;
/// Grille fine du panneau de réglage : cyan atténué (laisse la diagonale/cercle ressortir).
pub const GRID: u32 = 0x0000_6E6E;
/// Diagonale et cercle : cyan vif.
pub const LINE: u32 = 0x0000_FFFF;
/// Rectangle défilant : magenta.
pub const MOVING_RECT: u32 = 0x00FF_00FF;
/// Fond de la ligne HUD.
pub const HUD_BG: u32 = 0x0000_0000;
/// Encre du HUD : gris clair.
pub const HUD_FG: u32 = 0x00E8_E8E8;

/// Seuil de luminance (r+g+b > seuil, soit une moyenne > 16) pour qu'un point
/// braille soit allumé. En dessous, le point reste éteint.
pub const BRAILLE_LIT_SUM: u32 = 48;

/// Vitesse du rectangle défilant, en pixels logiques par seconde.
pub const SCROLL_PX_PER_SEC: f32 = 20.0;

/// Mode de rastérisation de la sonde.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ProbeMode {
    /// A — 1 pixel logique = 1 cellule, fond coloré + glyphe espace.
    #[default]
    Full,
    /// B — 1 pixel logique = ½ cellule verticale, `▀` (fg = haut, bg = bas).
    Half,
    /// C — 1 pixel logique = 1 point braille (cellule 2×4).
    Braille,
}

impl ProbeMode {
    /// Étiquette courte pour les touches/HUD (`A`, `B`, `C`).
    #[must_use]
    pub const fn tag(self) -> char {
        match self {
            Self::Full => 'A',
            Self::Half => 'B',
            Self::Braille => 'C',
        }
    }

    /// Nom court en minuscules (`full`, `half`, `braille`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Half => "half",
            Self::Braille => "braille",
        }
    }

    /// Pixels logiques par cellule `(dx, dy)`.
    #[must_use]
    pub const fn cell_px(self) -> (i32, i32) {
        match self {
            Self::Full => (1, 1),
            Self::Half => (1, 2),
            Self::Braille => (2, 4),
        }
    }

    /// Résolution logique `(largeur, hauteur)` en pixels pour une grille de
    /// `cols × rows` cellules.
    #[must_use]
    pub fn logical_size(self, cols: i32, rows: i32) -> (i32, i32) {
        let (dx, dy) = self.cell_px();
        (cols * dx, rows * dy)
    }

    /// Lignes logiques réservées au HUD (= la dernière rangée de cellules).
    #[must_use]
    pub const fn hud_reserve_rows(self) -> usize {
        self.cell_px().1 as usize
    }

    /// Analyse `a`/`b`/`c` (insensible à la casse).
    #[must_use]
    pub fn from_flag(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "a" | "full" => Some(Self::Full),
            "b" | "half" => Some(Self::Half),
            "c" | "braille" => Some(Self::Braille),
            _ => None,
        }
    }

    /// Mode suivant pour `Tab` (A → B → C → A).
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Full => Self::Half,
            Self::Half => Self::Braille,
            Self::Braille => Self::Full,
        }
    }
}

/// Découpe vertical : (ligne de début de la bande de dégradés, hauteur de bande).
///
/// `reserve` lignes logiques du bas sont réservées au HUD et exclues de la scène.
#[must_use]
pub fn band_layout(h: usize, reserve: usize) -> (usize, usize) {
    let usable = h.saturating_sub(reserve);
    let band_h = (usable / 4).clamp(6, 14).min(usable);
    (usable - band_h, band_h)
}

/// Peint la scène de test dans `px` (ligne-major, `w × h`), HUD exclu.
///
/// `hud_rows` lignes logiques du bas sont laissées noires (la barre HUD sera
/// dessinée par-dessus, côté cellules).
pub fn paint_scene(px: &mut [u32], w: usize, h: usize, hud_rows: usize, t: f32) {
    if w == 0 || h == 0 {
        return;
    }
    debug_assert_eq!(px.len(), w * h);
    let hud_rows = hud_rows.min(h);
    let (band_top, band_h) = band_layout(h, hud_rows);

    // a. Damier 1×1 noir / orange saturé sur toute l'image.
    for (i, slot) in px.iter_mut().enumerate() {
        let (x, y) = (i % w, i / w);
        *slot = if (x + y) % 2 == 0 {
            CHECKER_BLACK
        } else {
            CHECKER_ORANGE
        };
    }

    // b. Bande de dégradés : R, V, B puis gris noir→blanc.
    for row in 0..band_h {
        let y = band_top + row;
        let ramp = row * 4 / band_h;
        for x in 0..w {
            let v = if w > 1 {
                (x * 255 / (w - 1)) as u32
            } else {
                255
            };
            px[y * w + x] = match ramp {
                0 => v,
                1 => v << 8,
                2 => v << 16,
                _ => v | (v << 8) | (v << 16),
            };
        }
    }

    // Réserve HUD : noir opaque.
    for y in h - hud_rows..h {
        for x in 0..w {
            px[y * w + x] = 0;
        }
    }

    // c. Panneau de réglage (tiers droit) : traits fins, clippés à [0, band_top).
    //    Le reste de la zone damier reste pur damier (c'est lui dont le moiré
    //    doit être jugé). Une ligne de démarcation sépare les deux.
    let panel_x = (w * 3) / 5;
    if w >= 8 {
        for y in 0..band_top {
            px[y * w + panel_x] = LINE;
        }
    }
    for x in (panel_x + 1..w).step_by(3) {
        for y in 0..band_top {
            px[y * w + x] = GRID;
        }
    }
    for y in (0..band_top).step_by(3) {
        for x in panel_x + 1..w {
            px[y * w + x] = GRID;
        }
    }
    // Diagonale 1 px, du coin haut-droite vers le bas-gauche du panneau.
    if w > panel_x + 1 && band_top > 1 {
        let span = w - 1 - panel_x;
        for x in panel_x..w {
            let y = (band_top - 1) * (w - 1 - x) / span;
            px[y * w + x] = LINE;
        }
    }
    // Cercle de rayon ~20 px, centré dans le panneau.
    let panel_w = w - panel_x;
    let radius = 20usize.min(band_top / 2).min(panel_w / 2);
    if radius >= 3 {
        let cx = (panel_x + panel_w / 2) as f32;
        let cy = (band_top / 2) as f32;
        let r = radius as f32;
        for y in 0..band_top {
            for x in panel_x..w {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let d = dx.hypot(dy);
                if (d - r).abs() <= 0.6 {
                    px[y * w + x] = LINE;
                }
            }
        }
    }

    // d. Rectangle magenta défilant à ~20 px/s, en boucle.
    let rw = (w / 8).clamp(8, w.max(8));
    let rh = (band_top / 5).clamp(4, band_top.max(4));
    if rw >= 1 && rh >= 1 && band_top > 0 {
        let span = (w + rw) as f32;
        let travel = (t.max(0.0) * SCROLL_PX_PER_SEC) % span;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let x0 = travel as i64 - rw as i64;
        let y0 = (band_top - rh) / 2;
        for y in y0..y0 + rh {
            for x in 0..w {
                let lx = x as i64;
                if lx >= x0 && lx < x0 + rw as i64 {
                    px[y * w + x] = MOVING_RECT;
                }
            }
        }
    }
}

/// `true` si le pixel doit allumer un point braille (seuil r+g+b).
#[inline]
#[must_use]
pub fn braille_lit(p: u32) -> bool {
    let r = (p >> 16) & 0xFF;
    let g = (p >> 8) & 0xFF;
    let b = p & 0xFF;
    r + g + b > BRAILLE_LIT_SUM
}

/// Convertit les pixels logiques en cellules selon `mode`.
///
/// `cells` doit faire `cols × rows` avec `(w, h) == mode.logical_size(cols, rows)`.
pub fn rasterize(cells: &mut CellBuffer, px: &[u32], w: usize, h: usize, mode: ProbeMode) {
    debug_assert_eq!(px.len(), w * h);
    let cols = cells.cols();
    let rows = cells.rows();
    match mode {
        ProbeMode::Full => {
            for cy in 0..rows {
                for cx in 0..cols {
                    let p = px[cy as usize * w + cx as usize];
                    // Espace encre invisible : seul le fond porte la couleur.
                    cells.set(cx, cy, Cell::solid(0x20, 0, p));
                }
            }
        }
        ProbeMode::Half => {
            for cy in 0..rows {
                for cx in 0..cols {
                    let top = px[(2 * cy as usize) * w + cx as usize];
                    let bottom = px[(2 * cy as usize + 1) * w + cx as usize];
                    cells.set(cx, cy, Cell::solid(0x2580, top, bottom));
                }
            }
        }
        ProbeMode::Braille => {
            for cy in 0..rows {
                for cx in 0..cols {
                    let mut mask = 0u32;
                    let (mut sr, mut sg, mut sb, mut count) = (0u32, 0u32, 0u32, 0u32);
                    for dy in 0..4usize {
                        for dx in 0..2usize {
                            let p = px[(4 * cy as usize + dy) * w + 2 * cx as usize + dx];
                            if braille_lit(p) {
                                mask |= BRAILLE_DOTS[2 * dy + dx];
                                sr += (p >> 16) & 0xFF;
                                sg += (p >> 8) & 0xFF;
                                sb += p & 0xFF;
                                count += 1;
                            }
                        }
                    }
                    let fg = std::num::NonZeroU32::new(count).map_or(0, |n| {
                        let n = n.get();
                        ((sr / n) << 16) | ((sg / n) << 8) | (sb / n)
                    });
                    // U+2800 + bits ; fond noir (spécification de la sonde).
                    cells.set(cx, cy, Cell::solid(BRAILLE_BASE + mask, fg, 0x0000_0000));
                }
            }
        }
    }
}

/// Libellé HUD (ASCII uniquement — `hud::text` mappe le reste sur `?`).
///
/// # Errors
/// N'échoue jamais en pratique (`fmt::Write` sur `String`), la signature
/// `fmt::Result` est requise par [`std::fmt::Write::write_fmt`].
pub fn hud_line(mode: ProbeMode, w: i32, h: i32, out: &mut String) -> std::fmt::Result {
    out.clear();
    write!(
        out,
        "MODE {} ({}) {}x{} - [1] full [2] half [3] braille - Tab: mode - Q quitter",
        mode.tag(),
        mode.name(),
        w,
        h
    )
}

/// Dessine la ligne HUD sur la dernière rangée de cellules.
pub fn draw_hud(cells: &mut CellBuffer, text: &str) {
    let rows = cells.rows();
    let cols = cells.cols();
    hud::fill(cells, 0, rows - 1, cols, 1, HUD_BG);
    hud::text(
        cells,
        het_core::Anchor::BottomLeft,
        0,
        0,
        text,
        HUD_FG,
        HUD_BG,
    );
}

#[cfg(test)]
mod tests {
    // Même exception que het-term/het-native : paniquer est le comportement voulu ici.
    #![allow(clippy::expect_used)]

    use super::*;

    fn px_buffer(w: usize, h: usize) -> Vec<u32> {
        vec![0; w * h]
    }

    fn cell(cells: &CellBuffer, x: i32, y: i32) -> Cell {
        cells.get(x, y).copied().expect("cellule dans les bornes")
    }

    #[test]
    fn logical_size_scales_with_mode() {
        assert_eq!(ProbeMode::Full.logical_size(10, 5), (10, 5));
        assert_eq!(ProbeMode::Half.logical_size(10, 5), (10, 10));
        assert_eq!(ProbeMode::Braille.logical_size(10, 5), (20, 20));
        assert_eq!(ProbeMode::Full.hud_reserve_rows(), 1);
        assert_eq!(ProbeMode::Half.hud_reserve_rows(), 2);
        assert_eq!(ProbeMode::Braille.hud_reserve_rows(), 4);
    }

    #[test]
    fn full_mode_maps_one_pixel_to_one_cell_with_bg_fill() {
        let (w, h) = (4, 2);
        let mut px = px_buffer(w, h);
        px[1] = 0x0012_3456; // (1,0)
        px[w + 2] = 0x00AB_CD00; // (2,1)
        let mut cells = CellBuffer::new(4, 2).expect("grille");
        rasterize(&mut cells, &px, w, h, ProbeMode::Full);
        let c = cell(&cells, 1, 0);
        assert_eq!(c.glyph, u32::from(' '));
        assert_eq!(c.bg, 0x0012_3456);
        assert_eq!(cell(&cells, 2, 1).bg, 0x00AB_CD00);
    }

    #[test]
    fn half_mode_stacks_two_pixels_per_cell() {
        let (w, h) = (2, 4); // 2x2 cellules
        let mut px = px_buffer(w, h);
        px[0] = 0x0000_00FF; // (0,0) haut  -> fg
        px[w] = 0x00FF_0000; // (0,1) bas   -> bg
        px[1] = 0x0000_FF00; // (1,0)
        px[w + 1] = 0x0000_0000; // (1,1)
        let mut cells = CellBuffer::new(2, 2).expect("grille");
        rasterize(&mut cells, &px, w, h, ProbeMode::Half);
        let a = cell(&cells, 0, 0);
        assert_eq!(a.glyph, 0x2580);
        assert_eq!(a.fg, 0x0000_00FF);
        assert_eq!(a.bg, 0x00FF_0000);
        let b = cell(&cells, 1, 0);
        assert_eq!(b.fg, 0x0000_FF00);
        assert_eq!(b.bg, 0x0000_0000);
    }

    #[test]
    fn braille_mode_sets_the_right_dots() {
        // 1 cellule = 2x4 pixels ; un seul point allumé à la fois.
        let bits = [
            (0usize, 0usize, 0x01u32),
            (1, 0, 0x08),
            (0, 1, 0x02),
            (1, 1, 0x10),
            (0, 2, 0x04),
            (1, 2, 0x20),
            (0, 3, 0x40),
            (1, 3, 0x80),
        ];
        for (dx, dy, bit) in bits {
            let (w, h) = (2, 4);
            let mut px = px_buffer(w, h);
            px[dy * w + dx] = 0x00FF_FFFF; // blanc : allumé
            let mut cells = CellBuffer::new(1, 1).expect("grille");
            rasterize(&mut cells, &px, w, h, ProbeMode::Braille);
            let c = cell(&cells, 0, 0);
            assert_eq!(c.glyph, BRAILLE_BASE | bit, "point ({dx},{dy})");
            assert_eq!(c.bg, 0);
        }
    }

    #[test]
    fn braille_mode_unlit_dots_give_blank_glyph() {
        let (w, h) = (2, 4);
        let px = px_buffer(w, h); // tout noir
        let mut cells = CellBuffer::new(1, 1).expect("grille");
        rasterize(&mut cells, &px, w, h, ProbeMode::Braille);
        let c = cell(&cells, 0, 0);
        assert_eq!(c.glyph, BRAILLE_BASE);
        assert_eq!(c.fg, 0);
    }

    #[test]
    fn checkerboard_is_deterministic_and_alternates() {
        let (w, h) = (32, 16);
        let mut a = px_buffer(w, h);
        let mut b = px_buffer(w, h);
        paint_scene(&mut a, w, h, 1, 0.0);
        paint_scene(&mut b, w, h, 1, 0.0);
        assert_eq!(a, b, "la trame doit être déterministe à t fixé");
        // Damier : deux voisins horizontaux diffèrent. On prend la ligne y=1,
        // hors des traits de grille (y ≡ 0 mod 3, x ≡ 0 mod 3) et de la bande.
        assert_eq!(a[w + 1], CHECKER_BLACK);
        assert_eq!(a[w + 2], CHECKER_ORANGE);
    }

    #[test]
    fn moving_rect_advances_with_time() {
        let (w, h) = (64, 16);
        let mut early = px_buffer(w, h);
        let mut late = px_buffer(w, h);
        paint_scene(&mut early, w, h, 1, 1.0);
        paint_scene(&mut late, w, h, 1, 4.0);
        assert_ne!(early, late, "le rectangle doit défiler avec le temps");
    }

    #[test]
    fn hud_line_is_ascii_and_mentions_mode() {
        let mut s = String::new();
        hud_line(ProbeMode::Half, 209, 120, &mut s).expect("écriture dans un String");
        assert!(s.is_ascii());
        assert!(s.contains("MODE B (half) 209x120"));
        assert!(s.contains("[1] full"));
    }

    #[test]
    fn mode_parsing_roundtrip() {
        assert_eq!(ProbeMode::from_flag("a"), Some(ProbeMode::Full));
        assert_eq!(ProbeMode::from_flag("B"), Some(ProbeMode::Half));
        assert_eq!(ProbeMode::from_flag("braille"), Some(ProbeMode::Braille));
        assert_eq!(ProbeMode::from_flag("x"), None);
        assert_eq!(ProbeMode::Full.next(), ProbeMode::Half);
        assert_eq!(ProbeMode::Half.next(), ProbeMode::Braille);
        assert_eq!(ProbeMode::Braille.next(), ProbeMode::Full);
    }
}
