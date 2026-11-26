# HET — Architecture

> **Provenance.** Ce document est issu de `docs/ARCHITECTURE.md` du dépôt
> d'origine (expurgé, recentré sur le moteur) ; il fait foi ici et remplace
> l'original. L'implémentation C99 d'origine, elle, est **versionnée dans ce
> dépôt** comme oracle gelé : voir `test3Dterminal/` et la section « L'oracle C ».
> Les références de spec (`§…`) renvoient à ce document.

## Vue d'ensemble

HET est un moteur de rendu terminal **sans contenu** : un noyau logiciel qui
rastérise des triangles dans une grille de *cellules* (glyphes ASCII, Braille,
blocs), résout chaque cellule en glyphe/couleurs, et présente le résultat soit
en ANSI (natif), soit via WebGL2 (navigateur, wasm). Tout le reste — ciel,
décor, règles, HUD de jeu — est fourni par une **scène** implémentant le trait
`Scene`. Le dépôt livre une démo jouable (« Astre — RELAIS 07 », crate
`het-demo`) qui sert de **second consommateur de référence** du moteur, à côté
des consommateurs externes.

Principes structurants :

- le moteur est générique sur la scène (`App<S: Scene>`, `Engine<S: Scene>`) ;
- la frontière moteur/jeu est un trait, pas un crate de « jeu » lié au moteur ;
- aucun asset : la géométrie, le ciel et les glyphes sont procéduraux ;
- le même cœur Rust tourne en natif (terminal ANSI) et en wasm (WebGL2) — aucune
  divergence de logique, seul l'hôte change.

## Les 6 crates

Dépendances autorisées (toute autre arête est un bug de conception) :

```
het-core   ← (rien)
het-app    → het-core
het-term   → het-core, het-app
het-web    → het-core, het-app        (+ wasm-bindgen, performance.now() uniquement)
het-demo   → het-web, het-app, het-core   (lib rlib + cdylib wasm)
het-native → het-core, het-app, het-demo, het-term
```

| Crate | Type | Rôle |
| --- | --- | --- |
| `het-core` | rlib | Mathématiques (`Vec3`, matrices, `rgb_pack`…), rasteriseur à profondeur `1/z` (échantillons 2×4 par cellule), clipping Sutherland–Hodgman plan proche, résolution glyphes (`resolve`), `Cell`/`CellBuffer`/`DirtyTiles`, primitives HUD (`fill`, `text`), `Camera`, `Sky`, `CellRect`. **Zéro dépendance.** |
| `het-app` | rlib | Moteur générique : `App<S: Scene>`, `Scene`, boucle à pas fixe (`sim`), présenteurs (`Presenter`), CLI (`parse_args`), orbite caméra, métriques (`built_fps`/`presented_fps`), chrome HUD moteur, seam audio (`audio`). |
| `het-term` | rlib | Sortie terminal POSIX : session brute (`termios`/`ioctl`/`SIGTSTP`, `unsafe` confiné à `sys.rs`), encodeur ANSI différentiel (dirty tiles), `Presenter` natif. |
| `het-web` | rlib | `Engine<S: Scene>` pour hôte wasm : zoom (paliers entiers), `PresentInfo`, packing des instances GPU (8 octets/cellule), `atlas_slot_count` (512). Aucun `web-sys`/`js-sys` : le DOM et le GL vivent dans la coquille TS. |
| `het-demo` | rlib + cdylib | La démo « Astre — RELAIS 07 » : scène, ciel, décor, HUD de marque, et le **shim wasm** (`#[wasm_bindgen] pub struct App`) qui réexporte l'ABI web. |
| `het-native` | bin `het-demo` | Binaire natif : CLI, mode interactif, `--snapshot` (image unique sur stdout). |

La coquille TypeScript (`web/`) n'est pas un crate : modules ES natifs, aucun
bundler ; elle pilote `Engine` via l'ABI wasm et le DOM (clavier, HUD, WebGL2).

## Le trait `Scene`

Défini dans `het-app` (`crates/het-app/src/scene.rs`). Le moteur possède la
boucle ; la scène fournit le contenu :

```rust
pub trait Scene {
    /// Ciel échantillonné par rayon ; `None` = ciel noir.
    fn sky(&mut self) -> Option<&mut dyn Sky> { None }

    /// Compose le décor entre `Renderer::begin` et `Renderer::resolve`.
    fn compose(&mut self, renderer: &mut Renderer, camera: Camera, seconds: f64);

    /// Un pas de simulation fixe (cadencé par `App::advance`, pas par le rendu).
    fn tick(&mut self, tick: Tick) { let _ = tick; }

    /// Vide les événements sonores accumulés dans `out`.
    fn drain_audio(&mut self, out: &mut AudioEvents) { let _ = out; }

    /// HUD du jeu, dessiné AVANT le chrome moteur, APRÈS le rendu.
    fn hud(&mut self, buf: &mut CellBuffer, ctx: &HudContext<'_>) {
        let _ = (buf, ctx);
    }
}
```

Sémantique des trois hooks secondaires :

- **`tick`** — appelé **une fois par pas de simulation** (pas par frame
  affichée). `Tick { dt, paused, index }` : `index` est le rang global du pas
  depuis le démarrage. `paused` indique que la simulation est en pause ; les
  pas comptent quand même (le temps avance, l'état non). C'est le point
  d'entrée pour la logique de jeu et l'émission d'événements audio.
- **`drain_audio`** — le moteur n'émet et ne consomme **aucun** son. La scène
  accumule des [`AudioEvent`](#la-couture-audio) pendant `tick` ; la coquille
  (native ou web) draine via `App::drain_audio()` et route vers son propre
  sink. La scène n'a aucune garantie de timing de livraison.
- **`hud`** — dessiné dans le `CellBuffer` **après** `resolve`, **avant** le
  chrome moteur (barre de touches, moniteur, aide). La scène peint le fond de
  ses bandes (`het_core::hud::fill` ou `het_app::hud::fill_bar`) puis ses
  textes ; le chrome complète les libellés génériques par-dessus. Primitives
  `het_core::hud` uniquement.

`compose` est le seul membre obligatoire. `HudContext` donne accès à l'état
(`Orbit`), à `eye_y`, et aux dimensions de la grille — jamais au `Renderer`.

## Le pipeline de frame

Ordre exact (cf. `het-app/src/render.rs`), de `App::render` :

```text
1. Renderer::begin(camera, full_rect, sky)   ciel par échantillon (Sky ou noir)
2. Scene::compose(renderer, camera, t)       géométrie procédurale, 1/z depth
3. Renderer::resolve(mode)                    échantillons → CellBuffer (ASCII/Braille)
4. Scene::hud(&mut buf, ctx)                  HUD du jeu
5. hud::chrome(&mut buf, ctx)                 chrome moteur (par-dessus)
```

La présentation (`App::present`) est le **seul** point de sortie : le moteur ne
connaît pas le backend. Natif : `het-term` encode le différentiel ANSI entre
deux frames (dirty tiles). Web : le buffer d'instances est partagé avec la
coquille TS, qui dessine en WebGL2.

La simulation avance à pas fixe avec rattrapage borné (`MAX_CATCHUP`) ; si le
retard dépasse la borne, le surplus est abandonné et `frame` positionne le bit
`SIM_DROPPED`.

## L'ABI du shim wasm

Le shim vit dans `het-demo/src/wasm.rs` (`#[wasm_bindgen] pub struct App`) ;
la logique vit dans `het-web::Engine<S>`. **L'ABI est un contrat figé : elle ne
change pas d'un jeu à l'autre** — un consommateur TS écrit contre cette liste,
pas contre la démo. Exports :

| Export | Signature / rôle |
| --- | --- |
| `new(config_json)` | constructeur ; `{}` = défauts ; `JsError` si JSON invalide |
| `set_viewport_px(w, h)` | taille canvas en pixels device |
| `set_cell_px(px)` | palier de zoom (largeur de cellule) |
| `frame(now_ms) -> u32` | une image ; bits : `RENDERED=1<<0`, `SKIPPED=1<<1`, `ERROR=1<<2`, `SIM_DROPPED=1<<3`, `QUIT=1<<4`, `DIRTY=1<<5` |
| `push_key(code, down)` | clavier DOM → file Rust |
| `stats_json() -> string` | compteurs du HUD DOM (≈4 Hz) |
| `atlas_slot_count() -> u32` | **512** (32 × 16 slots ; le TS n'a pas la constante en dur) |
| `cell_px()`, `cells_ptr()`, `cells_len()` | géométrie + buffer d'instances |
| `info_ptr()`, `info_words()` | bloc `PresentInfo` ; **`info_words == 16`** (64 octets, `#[repr(C)]`) |
| `last_error() -> string` | `""` si aucune erreur |

Budget mémoire : le buffer d'instances fait **8 octets par cellule** (deux
`u32` : `fg | flags<<24 | slot_hi<<31` et `bg | …`), soit `cols × rows × 8`
octets, exposé en vue `Uint32Array` sur la mémoire wasm, réutilisé d'une frame
à l'autre (pas de copie, pas de sérialisation). `PresentInfo` (16 mots : ptrs,
dimension, letterbox, epoch, niveau de zoom, slots d'atlas, flags) est réécrit
en place à chaque frame ; son layout est figé par le test `layout_is_stable`.

`web/tests/smoke.mjs` vérifie cette ABI sans navigateur ; il tourne en CI.

## La couture audio

Module `het-app::audio`. **Contenu : des types, rien d'autre.**

- `AudioEvent` — `UiOpen`, `UiClose`, `UiConfirm`, `UiCancel`, `Alarm`,
  `Impact`, `EngineLoopStart`, `EngineLoopStop`, `Custom(u16)` (l'échappatoire
  sans allocation ni chaîne).
- `AudioEvents` — lot réutilisable accumulé par la scène (`push`/`drain`/`len`).
- `AudioSink` — trait implémenté par la **coquille**, jamais par le moteur.
- `App::drain_audio()` — point de sortie unique côté moteur.

**Pourquoi aucun backend ici ?** Parce qu'aucun jeu n'a encore émis un seul
événement : livrer `cpal`/`WebAudio` maintenant, c'est figer un choix de
backend sans contrainte réelle (formats, mixage, latence, spatialisation,
boucles vs one-shots). Le moteur livrera le backend **avec le premier jeu qui
en a besoin**, pas avant : natif via `cpal`, web via WebAudio. D'ici là :

- il n'existe **aucune ABI audio wasm** ;
- aucune **garantie de timing** : la livraison suit le cadencement des frames
  du consommateur ; un `EngineLoopStart` peut arriver groupé avec d'autres
  événements — le sink doit tolérer les lots ;
- le web n'émet rien aujourd'hui (la coquille n'implémente pas `AudioSink`).

## Invariants

1. **Le moteur est sans assets et sans jeu.** Aucune texture, aucun son, aucune
   donnée de niveau ; la géométrie est procédurale. La seule « œuvre » livrée
   est la démo `het-demo`.
2. **Le moteur ne dépend pas du jeu.** Sens autorisé : jeu → moteur. Jamais
   l'inverse ; `het-app`/`het-core`/`het-term`/`het-web` ne connaissent pas
   `het-demo`.
3. **Aucun `unsafe` écrit à la main** hors `het-term/src/sys.rs` (FFI POSIX,
   `unsafe` confiné par `#![allow(unsafe_code)]` de **module**, le reste du
   workspace interdit `unsafe` via `[lints] unsafe_code = "forbid"`). Côté web,
   `wasm-bindgen` génère son enrobage ; notre code n'en écrit pas.
4. **`panic = "abort"` en release**, pas de déroulage à travers la frontière
   wasm ; erreurs récupérables via `Result`/`JsError`.
5. **Cellules** : `Cell` est `#[repr(C)]`, 16 octets (`glyph/fg/bg: u32`,
   `flags: u16`, padding explicite) ; le buffer d'instances GPU est packé à
   **8 octets/cellule** ; `DirtyTiles` est un bitfield de 64 bits par 2048
   cellules.
6. **Golden gelés** : la parité C↔Rust (FNV-1a sur le `CellBuffer`) est une
   valeur gelée ; une divergence est une régression, jamais à « régénérer ».
   L'oracle C qui les définit est versionné ici, dans `test3Dterminal/`.
7. **Aucun `unwrap`/`expect`** hors tests (`clippy::unwrap_used` deny).

## L'oracle C (`test3Dterminal/`)

L'implémentation C99 d'origine du moteur est versionnée **dans ce dépôt**, sous
`test3Dterminal/`. Elle est **gelée** : c'est la référence immuable des goldens,
on n'y touche pas.

- **Hors workspace Cargo** (aucun `Cargo.toml`) et jamais construite par la CI :
  elle se compile à la demande, dans son dossier — `make` (binaire de démo
  `astre`), `make check` (tests `tests/render.c`), `make golden` (hashes).
- `crates/het-core/tests/golden_c_parity.rs` **ne compile pas** le C : il
  recalcule le FNV-1a côté Rust et le compare à cinq constantes gelées. Le C
  n'est donc pas requis pour `cargo test`.
- `test3Dterminal/tests/golden.c` rejoue le même scénario dans le C et imprime
  les cinq hashes : c'est le seul usage de ce dossier — vérifier les constantes
  de façon indépendante.
- Une divergence est une **régression du portage Rust**, jamais une raison de
  retoucher le C ni de « régénérer » les goldens.
- Les artefacts de build (`*.o`, `astre`, `tests/render`, `tests/golden`) sont
  ignorés par git.

## Gates CI

`.github/workflows/ci.yml`, déclenché sur push `main` et PR :

| Job | Étapes |
| --- | --- |
| `rust` | `cargo fmt --all --check` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace` (les goldens ne requièrent **pas** `cc` ; `build-essential` est installé uniquement pour `make golden` sur l'oracle `test3Dterminal/`) |
| `web` | toolchain wasm32 · Node 20 · `wasm-pack build --release --target web` (crate `het-demo`, `--out-dir` relatif au crate) · `npm ci` · `node tests/smoke.mjs` · `npm run typecheck` |

Pas de publication crates.io en CI à ce stade (décision explicite requise).

## Roadmap

1. **Stabilité API** — geler `het-core`/`het-app` (trait `Scene`, `Presenter`,
   ABI wasm) en vue d'un `1.0.0` semver ; jusque-là, toute mineure peut casser.
2. **Publication crates.io** — après `1.0.0`, en workflow séparé déclenché par un
   tag `v*` ; aujourd'hui : dépendances git épinglées par `rev` (les tags semver
   viendront avec la stabilisation).
3. **Backend audio** — `cpal` (natif) et WebAudio (web), au premier besoin réel
   d'un jeu ; la couture (`AudioEvent`/`AudioSink`) ne bougera pas.
4. **Diff GPU** — la coquille web re-uploade tout l'atlas de cellules par frame
   en v1 ; l'upload par tuiles sales (`DirtyTiles`) est le chantier
   d'optimisation suivant.
