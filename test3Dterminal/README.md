# test3Dterminal — oracle C gelé de HET

> **Référence gelée (2026-11-24). NE PAS MODIFIER ces sources.**
> Ce dossier contient l'implémentation C99 d'origine du moteur, désormais porté en
> Rust dans `crates/` (crate `het-core`). Il ne participe **pas** au workspace Cargo :
> il sert uniquement d'**oracle de parité** — la référence immuable des golden hashes
> FNV-1a vérifiés par `crates/het-core/tests/golden_c_parity.rs`. Une divergence de
> hash est une régression du Rust, jamais une raison de retoucher le C.
>
> Aucun artefact de build n'est versionné (voir `.gitignore`).

Le C et le Rust doivent produire le **même `CellBuffer`** à scène, caméra et grille
identiques. L'oracle est figé précisément pour que cette égalité soit vérifiable à
tout moment, sans dépendre d'une version antérieure du portage.

## Contenu

| Fichier | Rôle |
| --- | --- |
| `term3d.c` / `term3d.h` | Cœur : caméra, triangles, rasterisation à profondeur, résolution ASCII/Braille, HUD. C'est ce fichier que `golden_c_parity.rs` prend pour référence. |
| `terminal.c` / `terminal.h` | Couche terminal : touches, taille de fenêtre, présentation ANSI différentielle. |
| `demo.c` | Boucle de démo et CLI (`--snapshot`, `--time`, `--size`, `--mode`, `--palette`, `--cell-aspect`). Compile le binaire de démonstration `astre`. |
| `demo_scene.c` / `demo_scene.h` | Géométrie, éclairage des faces, animation (la scène `het-demo` en est la transposition). |
| `tests/render.c` | Cas de référence : profondeur, découpage, glyphes, ancrage du HUD. C'est ce scénario que reproduit `golden_c_parity.rs` (grille 40 × 20, caméra de `render.c`, deux triangles, trois appels HUD). |
| `tests/golden.c` | Harnais d'oracle : rejoue le scénario dans l'API publique et imprime les 5 hashes FNV-1a comparés aux constantes du test Rust. |
| `Makefile` | Compilation *à la demande* : binaire de démo, tests C, `clean`. |

## Compiler et lancer la démo

La démo place la caméra en orbite autour de la navette NX-04, en vol stationnaire sur
le relais 07. Le rendu se fait en Braille couleur par défaut, cadence cible 60 images
par seconde ; une fenêtre de **120 × 40 caractères** permet de lire les détails.

```sh
make            # binaire de démo : ./astre
./astre
make check      # tests C (tests/render.c)
make clean
```

Sans Make :

```sh
cc -O2 -std=c99 demo.c demo_scene.c term3d.c terminal.c -lm -o astre
./astre
```

| Touche | Action |
| --- | --- |
| ← → / ↑ ↓ | Tourner autour de la navette / changer la hauteur de vue |
| + / − | Rapprocher / éloigner la caméra |
| Espace | Mettre l'animation en pause ou la reprendre. La caméra reste contrôlable |
| M | Basculer entre ASCII et Braille sur la même vue |
| Tab | Masquer ou afficher le HUD |
| P | Afficher ou masquer le moniteur de performances |
| R | Retrouver le cadrage initial et l'orbite automatique |
| H / Q | Afficher l'aide / quitter |

Sous Windows (MinGW-w64) : `mingw32-make astre.exe`.

## Régénérer les goldens (rare, et jamais pour faire passer un test)

Le test `crates/het-core/tests/golden_c_parity.rs` **ne compile pas** le C : il
recalcule le FNV-1a côté Rust et le compare à des constantes gelées. Ce dossier ne
sert que si l'on doit vérifier ces constantes de façon indépendante, c'est-à-dire
rejouer l'oracle pour confirmer qu'il n'a pas bougé.

```sh
# depuis ce dossier (make golden compile tests/golden.c avec term3d.o)
make golden
# ascii   40x20 73e35a51a4b60d27
# braille 40x20 62e77785a161ae81
# hud     40x20 616c35d2dd6e6620
# hud     23x9  46f5288abe0636c6
# braille 23x9  971b37ae1a9819d4
```

Les cinq hashes imprimés doivent être **identiques** à ceux de
`crates/het-core/tests/golden_c_parity.rs`. S'ils diffèrent, c'est le portage Rust qui
a régressé — pas le C, qui est gelé.

## Rasterisation et couleurs (référence)

Le moteur rasterise les triangles en perspective et teste la profondeur sur
**2 × 4 échantillons par cellule** : à 120 × 40 caractères, la géométrie est calculée
sur une grille de 240 × 160. La projection tient compte des proportions de la police ;
les triangles qui traversent le plan proche sont découpés.

- **ASCII** — caractères imprimables de l'ASCII, caractère de contour ou de densité,
  couleurs d'encre et de fond réglées séparément.
- **Braille** — motifs Unicode à huit points (plus demi-blocs et quadrants quand la
  forme s'y prête) ; chaque cellule dispose de deux couleurs.

Le mode couleur par défaut est le RVB 24 bits ; `--palette 256` cible une palette
indexée. `--cell-aspect 0.45` corrige une cellule de 9 × 20 pixels.

## Captures et vérification

```sh
./astre --snapshot --time 8 --size 120x40 > navette.ans   # image ANSI reproductible
./astre --snapshot --plain --size 80x24                  # sans séquences de couleur
make check                                               # profondeur, découpage, HUD
```

## Réutiliser le moteur C

[term3d.h](term3d.h) expose la caméra, les triangles, la conversion en caractères et
le HUD ; [terminal.h](terminal.h) gère les touches, la taille de fenêtre et la
présentation ANSI. Le backend conserve la dernière image et n'écrit que les cellules
modifiées ; l'écran alternatif est libéré à la sortie. Pour une boucle de jeu :
`t3_begin`, dessiner, `t3_resolve`, HUD, puis `t3_present`. [demo.c](demo.c) montre la
boucle complète avec clavier et redimensionnement.

> Pour du code **nouveau**, utilisez le crate Rust `het-core` : c'est le moteur
> maintenu. Ce dossier n'existe que pour la parité.
