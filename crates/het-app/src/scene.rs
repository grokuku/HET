//! La scène : tout ce qui est spécifique au jeu, vu par le moteur.
//!
//! Le moteur possède la boucle (simulation à pas fixe, rendu, HUD chrome, présentation) ;
//! la scène fournit le **contenu** : le ciel, le décor, et — optionnellement — des
//! événements audio et un HUD propre au jeu. Le seul contrat obligatoire est
//! [`Scene::compose`] ; tout le reste a un défaut sain.
//!
//! Une scène ne touche jamais le `CellBuffer` pour son décor (c'est le rôle de
//! [`Scene::compose`], via les primitives de `Renderer`) ; [`Scene::hud`], elle, dessine
//! dans le tampon **après** le rendu et **avant** le chrome moteur
//! ([`crate::hud`]) : c'est l'endroit pour la marque du jeu (titre, badge, bandeau).
//!
//! Exemple minimal :
//!
//! ```
//! use het_app::Scene;
//! use het_core::{Camera, Renderer};
//!
//! struct Vide;
//! impl Scene for Vide {
//!     fn compose(&mut self, _renderer: &mut Renderer, _camera: Camera, _seconds: f64) {}
//! }
//! ```
//!
//! Voir `het-demo` pour une scène complète (décor Astre).

use het_core::{Camera, CellBuffer, Renderer, Sky};

use crate::audio::AudioEvents;
use crate::orbit::Orbit;

/// Un pas de simulation fixe (jamais une frame).
///
/// Livré par [`crate::App::advance`] **une fois par pas de simulation exécuté** —
/// pas par image affichée : l'état de jeu et l'audio sont cadencés par `Sim`, pas par
/// le rendu. `index` est le rang global du pas depuis la création de la simulation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// Durée du pas, en secondes (`1 / tick_hz`).
    pub dt: f32,
    /// `true` si la simulation était en pause (les pas comptent quand même).
    pub paused: bool,
    /// Rang du pas depuis le démarrage (0-based).
    pub index: u64,
}

/// Ce que le moteur sait et que la scène peut afficher, **sans** accès au `Renderer`.
///
/// Les champs sont un instantané : `orbit` décrit la caméra et les drapeaux HUD, `eye_y`
/// est l'ordonnée de l'œil de la caméra rendue, `cols`/`rows` la grille courante.
pub struct HudContext<'a> {
    /// État orbital courant (caméra, drapeaux `hud`/`monitor`/`help`, moyennes).
    pub orbit: &'a Orbit,
    /// Ordonnée de l'œil de la caméra rendue (altitude affichée).
    pub eye_y: f32,
    /// Largeur de la grille en cellules.
    pub cols: i32,
    /// Hauteur de la grille en cellules.
    pub rows: i32,
}

/// Ce qu'un jeu fournit au moteur.
///
/// Seul [`Scene::compose`] est obligatoire. Les autres points d'extension ont des
/// défauts silencieux : un moteur sans jeu (tests, ciel noir) n'a rien à implémenter.
pub trait Scene {
    /// Ciel échantillonné par rayon ; `None` = ciel noir.
    ///
    /// Le `Sky` retourné est emprunté pour la durée de [`Renderer::begin`] ;
    /// `None` reproduit le `sky = NULL` du C (échantillons à noir).
    fn sky(&mut self) -> Option<&mut dyn Sky> {
        None
    }

    /// Compose le décor entre `Renderer::begin` et `Renderer::resolve`.
    fn compose(&mut self, renderer: &mut Renderer, camera: Camera, seconds: f64);

    /// Un pas de simulation fixe (cadencé par [`crate::App::advance`], pas par le rendu).
    fn tick(&mut self, tick: Tick) {
        let _ = tick;
    }

    /// Vide les événements sonores accumulés dans `out`.
    ///
    /// Le moteur ne les consomme pas lui-même : la coquille (natif/web) les draine via
    /// [`crate::App::drain_audio`] et les route vers son propre sink.
    fn drain_audio(&mut self, out: &mut AudioEvents) {
        let _ = out;
    }

    /// HUD propre au jeu, dessiné **avant** le chrome moteur ([`crate::hud`]).
    ///
    /// Primitives `het_core::hud` uniquement. Le chrome (barre de touches, moniteur,
    /// aide) est écrasé par-dessus : le jeu dessine le fond de ses bandes (via
    /// [`crate::hud::fill_bar`] ou `het_core::hud::fill`) puis ses textes, le chrome
    /// complète ensuite les libellés génériques.
    fn hud(&mut self, buf: &mut CellBuffer, ctx: &HudContext<'_>) {
        let _ = (buf, ctx);
    }
}
