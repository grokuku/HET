# HET

[![CI](https://github.com/grokuku/HET/actions/workflows/ci.yml/badge.svg)](https://github.com/grokuku/HET/actions/workflows/ci.yml)

**HET — moteur de rendu terminal en Rust — cellules, Braille/ANSI, WebGL2.**

HET est un moteur de rendu temps réel pour jeux et applications visuelles : une
scène 3D est rastérisée dans une grille de cellules (glyphes Braille, ASCII et
blocs), puis présentée dans un terminal (natif, ANSI différentiel) ou dans le
navigateur (WebGL2, wasm). Pas de moteur de jeu complet, pas d'éditeur : le
cœur réutilisable — maths, rasteriseur à profondeur, résolution en glyphes,
boucle à pas fixe — et une démo jouable (« Astre — RELAIS 07 ») qui prouve le
chemin complet. Le moteur ne contient **aucun asset** : géométrie procédurale
uniquement.

## Statut

**v0.1.0 — pré-1.0.** L'API n'est pas stable : toute version `0.x` peut casser
la compatibilité. Épinglez une révision exacte (`rev`).

## Arborescence

Workspace Cargo à la racine du dépôt ; 6 crates :

| Crate | Rôle |
| --- | --- |
| `het-core` | Cœur : maths, rasteriseur, résolution en cellules, `CellBuffer`, HUD de base. Zéro dépendance. |
| `het-app` | Moteur générique : `App<S: Scene>`, boucle à pas fixe, HUD (chrome), CLI, seam audio. |
| `het-term` | Sortie terminal : session brute (POSIX) + encodeur ANSI différentiel. |
| `het-web` | Moteur générique `Engine<S: Scene>` pour hôte wasm (`rlib`, pas de `web-sys`). |
| `het-demo` | Contenu de la démo « Astre — RELAIS 07 » (scène, ciel, HUD, shim wasm). |
| `het-native` | Binaire `het-demo` : démo native, `--snapshot` pour les goldens. |

La coquille web TypeScript vit dans `web/` (ES modules, aucun framework, aucun
bundler). Voir [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) pour le détail.

`test3Dterminal/` est l'**oracle C gelé** — l'implémentation C99 d'origine, hors
workspace, qui sert uniquement de référence aux goldens de parité (compilée à la
demande, jamais par la CI) : [test3Dterminal/README.md](test3Dterminal/README.md).

## Démarrage rapide

```sh
cargo run -p het-native --bin het-demo
```

Options (aide complète : `--help`) :

```sh
cargo run -p het-native --bin het-demo -- --help
cargo run -p het-native --bin het-demo -- --snapshot --plain --no-hud --size 120x40 --time 8
```

`--snapshot` rend une seule image sur stdout (utilisé par les tests golden),
`--plain` force la palette monochrome, `--no-hud` masque le HUD, `--size` fixe
la grille, `--time` fixe le temps de scène.

## Build web

```sh
cd web
npm install
npm run build:wasm   # wasm-pack : crates/het-demo → web/pkg
npm run build        # build:wasm + tsc (web/dist)
npm run typecheck    # tsc --noEmit
node tests/smoke.mjs # smoke test de l'ABI wasm (sans navigateur)
```

Puis servir `web/` statiquement (`python3 -m http.server 8000 --directory web`)
et ouvrir <http://localhost:8000/>. Détails : [web/README.md](web/README.md).

## Consommer HET

HET n'est pas encore publié sur crates.io : la consommation se fait par dépendance
Git, épinglée sur une révision (`rev`) — aujourd'hui la pointe de `main`.
Des tags semver `vX.Y.Z` viendront avec la stabilisation de l'API ; il n'y a **rien
à créer ni à pousser** pour consommer HET dès maintenant :

```toml
[dependencies]
het-app = { git = "https://github.com/grokuku/HET", rev = "dbac58063dd32997cedbe5b3cee83a2abc37c50d" }
het-core = { git = "https://github.com/grokuku/HET", rev = "dbac58063dd32997cedbe5b3cee83a2abc37c50d" }
```

Pour récupérer une version plus récente du moteur, changez le `rev` ci-dessus
(c'est le seul endroit à modifier).

En développement, pour tester des modifications **locales** de HET depuis ton
propre workspace, utilise un `[patch]` dans ton `.cargo/config.toml` — voir
[`.cargo/config.toml.exemple`](.cargo/config.toml.exemple) :

```toml
[patch."https://github.com/grokuku/HET"]
het-core = { path = "../HET/crates/het-core" }
het-app  = { path = "../HET/crates/het-app" }
# …
```

### Créer une scène

Un jeu fournit sa scène au moteur ; lui seul implémente la logique :

```rust
use het_app::Scene;
use het_core::{Camera, Renderer};

struct Vide;

impl Scene for Vide {
    // Seul membre obligatoire : le décor, dessiné entre begin et resolve.
    fn compose(&mut self, renderer: &mut Renderer, camera: Camera, seconds: f64) {}
}
```

Le trait `Scene` propose aussi des points d'extension optionnels : `sky`
(ciel échantillonné par rayon), `hud` (HUD du jeu, dessiné avant le chrome
moteur), `tick` (pas fixe) et `drain_audio` (événements audio sortants). Voir
`Scene` dans `crates/het-app/src/scene.rs` et `het-demo` pour un exemple complet.

## Politique de version

- Semver ; les tags `vX.Y.Z` viendront avec la stabilisation (d'ici là : `rev`).
- En `0.x`, une version mineure peut casser l'API (pré-1.0).
- `1.0.0` marquera la stabilité de l'API publique (`het-core`, `het-app`).
- Publication crates.io envisagée après stabilisation ; d'ici là : dépendances git épinglées par `rev`.

## Licence

MIT — voir [LICENSE](LICENSE). HET ne contient **aucun asset tiers** (toute la
géométrie et tous les glyphes sont procéduraux) et **aucun code GPL**.

## Contribuer

Avant toute PR, les trois gates doivent passer :

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

La CI (`.github/workflows/ci.yml`) rejoue ces gates plus le build wasm et le
smoke test. Les golden tests de parité (FNV-1a sur le `CellBuffer`) sont des
valeurs gelées : ne pas les « régénérer » pour faire passer une régression.

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — architecture du moteur : crates,
  trait `Scene`, pipeline de frame, ABI wasm, invariants, oracle C, roadmap.
- [test3Dterminal/README.md](test3Dterminal/README.md) — oracle C gelé : le
  compilateur, le harnais `tests/golden.c` et la comparaison des hashes.
- [web/README.md](web/README.md) — coquille web (WebGL2, smoke test, touches).
- [CHANGELOG.md](CHANGELOG.md) — historique des versions.
