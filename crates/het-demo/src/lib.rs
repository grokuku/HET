//! # het-demo
//!
//! Scène de la démonstration Astre — port de `test3Dterminal/demo_scene.c` et de la
//! caméra orbitale de `test3Dterminal/demo.c` (C-REF, gelé le 2026-11-24), conformément
//! à `docs/ARCHITECTURE.md` §B.2 et §G.1/G.2.
//!
//! ## Contenu
//!
//! | Module | Origine C | Rôle |
//! | --- | --- | --- |
//! | [`camera`] | `demo.c:{camera_for,reset_camera,limit}` | réexport de `het_core::camera` (déplacée en P2) |
//! | [`sky`] | `demo_scene.c:{sky,hash2}` | dégradé, planète à anneaux, étoiles |
//! | [`lighting`] | `demo_scene.c:{normal,paint}` | éclairage diffus et brume |
//! | [`primitives`] | `demo_scene.c:{tri,quad,box,drum,annulus,loft,section,radial}` | primitives et [`primitives::Builder`] |
//! | [`world`] | `demo_scene.c:{terrain,pad,loft,ship,beacon,draw_port}` | décor, navette, [`world::Scene::compose`] |
//! | [`hud`] | `demo.c:overlay` (moitié marque) | badge ` ASTRE `, titre « RELAIS 07 », bandeau « NX-04 » |
//! | `wasm` (privé, `wasm32` uniquement) | Phase 3 | shim `#[wasm_bindgen]` : exports `App` pour la coquille web |
//!
//! [`DemoScene`] est l'implémentation de [`het_app::Scene`] : le moteur (`het-app`)
//! apporte la boucle, le rendu et le chrome HUD générique ; la scène apporte le ciel,
//! le décor et la marque de la démo.
//!
//! ## Déterminisme
//!
//! La scène n'appelle **aucune** horloge : tout dépend de `(caméra, seconds)`. Deux
//! compositions avec les mêmes entrées produisent des cellules identiques, ce qui rend
//! `het-demo --snapshot --time T` reproductible et testable (§H.1 `scene_determinism`).
//!
//! ## Parité
//!
//! Les pièges de portage de §G.3 sont traités là où ils apparaissent et signalés en
//! commentaire : division `f64` dans `normal`, troncature `f32 -> i32` de `t3_rgb`,
//! `hash2` en arithmétique wrappante, `2*PI` évalué en `f32` et `mask`/`col & 254`
//! du ciel. Aucune constante n'a été « améliorée ».

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod hud;
pub mod lighting;
pub mod primitives;
pub mod sky;
pub mod world;

// Shim `#[wasm_bindgen]` pour `wasm-pack build --target web` (P5) : re-exporte l'ABI
// historique (`App`) par-dessus `het_web::Engine<DemoScene>`. Compilé uniquement pour
// `wasm32` : l'hôte natif n'a rien à faire de `wasm-bindgen`.
#[cfg(target_arch = "wasm32")]
mod wasm;

use het_app::{HudContext, Scene as SceneTrait};
use het_core::{Camera, CellBuffer, Renderer};

// Réexport de compatibilité : la caméra vit dans `het_core::camera` depuis P2.
pub use het_core::camera;
pub use lighting::{normal, paint};
pub use primitives::{radial, Builder, Section};
pub use sky::{hash2, DemoSky};
pub use world::{compose, Scene};

/// La scène de la démo Astre : ciel étoilé + décor de la plate-forme.
///
/// Passe à [`het_app::App`] pour obtenir l'application complète (boucle, HUD chrome,
/// snapshot…) : `App::new(options, DemoScene::default())`.
#[derive(Clone, Copy, Debug, Default)]
pub struct DemoScene {
    sky: DemoSky,
}

impl SceneTrait for DemoScene {
    fn sky(&mut self) -> Option<&mut dyn het_core::Sky> {
        Some(&mut self.sky)
    }

    fn compose(&mut self, renderer: &mut Renderer, camera: Camera, seconds: f64) {
        // Signature C conservée (`draw_port`) : comportement inchangé image pour image.
        world::compose(renderer, camera, seconds);
    }

    fn hud(&mut self, buf: &mut CellBuffer, ctx: &HudContext<'_>) {
        hud::astre_chrome(buf, ctx);
    }
}
