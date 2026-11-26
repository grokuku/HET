//! Seam audio du moteur : le jeu émet des événements, le **consommateur** décide d'en
//! faire du son.
//!
//! **Rien n'est câblé ici.** Ce module ne contient aucun backend : pas de `cpal`, pas de
//! WebAudio, pas de crate vide publiée pour la forme. Il existe pour que le moteur et
//! les jeux puissent parler d'audio sans traîner un choix de backend.
//!
//! ## État réel (honnête)
//!
//! - Aucun jeu n'émet encore d'événement : le point d'émission prévu est
//!   `App::advance`, qui livre les [`Tick`](crate::scene::Tick) **par pas de simulation**
//!   (pas par frame) ; la scène y répond via [`Scene::tick`](crate::scene::Scene::tick)
//!   et accumule ses [`AudioEvent`] dans un `AudioEvents`.
//! - [`App::drain_audio`](crate::App::drain_audio) permet au shell (natif ou web) de
//!   vider ces événements et de les passer à son [`AudioSink`].
//! - **Pas d'ABI wasm** : aucun export audio n'existe côté `het-web`, et il n'y a
//!   **aucune garantie de timing** — la livraison dépend du cadencement des frames du
//!   consommateur, pas d'une horloge temps réel. Un événement `EngineLoopStart` peut
//!   arriver tard ou être groupé avec d'autres : le consommateur doit tolérer les lots.
//! - L'implémentation réelle (natif : `cpal` ; web : WebAudio) viendra **avec le premier
//!   jeu qui en a besoin**, pas avant. D'ici là, tout `AudioSink` est fourni par la
//!   coquille, jamais par le moteur.

/// Événement sonore émis par une scène.
///
/// Les variantes nommées couvrent les besoins connus à ce jour ; [`Custom`](Self::Custom)
/// laissent la porte ouverte sans figer une ABI prématurément.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioEvent {
    /// Ouverture d'un panneau d'interface.
    UiOpen,
    /// Fermeture d'un panneau d'interface.
    UiClose,
    /// Validation (choix confirmé).
    UiConfirm,
    /// Annulation / retour en arrière.
    UiCancel,
    /// Alarme (avertissement non confirmé).
    Alarm,
    /// Impact / collision.
    Impact,
    /// Début de boucle moteur.
    EngineLoopStart,
    /// Fin de boucle moteur.
    EngineLoopStop,
    /// Événement propre au jeu, identifié par le jeu (pas d'allocation, pas de chaîne).
    Custom(u16),
}

/// Lot d'événements accumulés par une scène entre deux drains.
///
/// Tampon réutilisable : vider avec [`AudioEvents::drain`], pas de copie.
#[derive(Default)]
pub struct AudioEvents {
    buf: Vec<AudioEvent>,
}

impl AudioEvents {
    /// Ajoute un événement au lot.
    pub fn push(&mut self, e: AudioEvent) {
        self.buf.push(e);
    }

    /// Vide le lot, en rendant les événements dans l'ordre d'émission.
    pub fn drain(&mut self) -> impl Iterator<Item = AudioEvent> + '_ {
        self.buf.drain(..)
    }

    /// `true` si aucun événement n'est en attente.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Nombre d'événements en attente.
    pub fn len(&self) -> usize {
        self.buf.len()
    }
}

/// Destinataire des événements audio.
///
/// Le moteur n'en fournit **aucun** : c'est la coquille (binaire natif, page web) qui
/// implémente ce trait — ou l'ignore, en ne drainant jamais.
pub trait AudioSink {
    /// Traite un événement. Appelé une fois par événement, dans l'ordre d'émission.
    fn handle(&mut self, ev: AudioEvent);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_accumulate_and_drain_in_order() {
        let mut events = AudioEvents::default();
        assert!(events.is_empty());
        events.push(AudioEvent::EngineLoopStart);
        events.push(AudioEvent::Impact);
        events.push(AudioEvent::Custom(42));
        assert_eq!(events.len(), 3);
        let drained: Vec<_> = events.drain().collect();
        assert_eq!(
            drained,
            vec![
                AudioEvent::EngineLoopStart,
                AudioEvent::Impact,
                AudioEvent::Custom(42)
            ]
        );
        assert!(events.is_empty());
        assert_eq!(events.len(), 0);
    }
}
