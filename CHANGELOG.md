# Changelog

Tous les changements notables de HET sont consignés ici.
Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/),
la version suit [SemVer](https://semver.org/lang/fr/) (tant que le projet est en
`0.x`, une version mineure peut casser l'API).

## [0.1.0] — 2026-11-26

### Added

- Import initial du moteur (renommé `astre-*` → `het-*`) : `het-core`,
  `het-app`, `het-term`, `het-web`, `het-demo`, `het-native`.
- Trait `Scene` générique (`App<S: Scene>`, `Engine<S: Scene>`) : le jeu fournit
  ciel, décor, HUD, tick et événements audio ; le moteur garde la boucle.
- Démo jouable « Astre — RELAIS 07 » (`het-demo`, binaire `het-demo` via
  `het-native`) ; shim wasm `het-demo` exposant l'ABI `App` (voir `docs/ARCHITECTURE.md`).
- Couture audio : `AudioEvent`, `AudioEvents`, `AudioSink` (types uniquement ;
  aucun backend, aucun export ABI).
- Coquille web TypeScript (WebGL2, sans framework) dans `web/` + smoke test
  `web/tests/smoke.mjs`.
- Documentation : `README.md`, `docs/ARCHITECTURE.md` (recentré moteur).
- Oracle C **gelé** `test3Dterminal/` (sources seules, hors workspace) : référence
  immuable des goldens de parité, compilée à la demande (`make`, `make check`,
  `make golden`) et jamais par la CI.
- CI GitHub Actions (`.github/workflows/ci.yml`) : fmt, clippy `-D warnings`,
  tests workspace (dont goldens FNV-1a), build wasm + smoke + typecheck.
- Métadonnées Cargo workspace (`homepage`, `documentation`, `keywords`,
  `categories`, `readme`) et `.cargo/config.toml.exemple` pour le `[patch]` local.

[0.1.0]: https://github.com/grokuku/HET/commit/dbac58063dd32997cedbe5b3cee83a2abc37c50d
