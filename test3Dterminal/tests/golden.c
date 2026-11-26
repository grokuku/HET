/* Vérification de l'oracle : reproduit, en C, les goldens de
 * crates/het-core/tests/golden_c_parity.rs (FNV-1a 64 sur le CellBuffer).
 *
 * Ce programme n'est PAS le moteur : c'est le harnais qui rejoue le scénario de
 * tests/render.c sur l'API publique term3d.h et imprime les cinq hashes gelés.
 * Il ne doit pas être modifié (sauf ajout d'un cas, jamais correction d'un hash).
 *
 *   make golden && ./tests/golden
 *
 * Sortie attendue (identique aux constantes du test Rust) :
 *   ascii   40x20 73e35a51a4b60d27
 *   braille 40x20 62e77785a161ae81
 *   hud     40x20 616c35d2dd6e6620
 *   hud     23x9  46f5288abe0636c6
 *   braille 23x9  971b37ae1a9819d4
 */
#include "../term3d.h"

#include <stdint.h>
#include <stdio.h>

static const T3Color red = {250, 34, 20}, blue = {10, 40, 220};
static const T3Camera camera = {{0, 0, 0}, {0, 0, -1}, 1.0f, 0.5f, 0.5f};

/* FNV-1a 64 bits, même alimentation que `hash_cells` côté Rust :
 * glyph, fg packé 0x00RRGGBB, bg packé, flags (toujours 0 en C), 4 octets LE. */
static uint64_t hash_cells(const T3Frame *f) {
    uint64_t h = 0xcbf29ce484222325ULL;
    int n = t3_cols(f) * t3_rows(f);
    const T3Cell *cells = t3_cells(f);
    for (int i = 0; i < n; ++i) {
        uint32_t words[4];
        words[0] = cells[i].glyph;
        words[1] = ((uint32_t)cells[i].fg.r << 16) | ((uint32_t)cells[i].fg.g << 8) |
                   (uint32_t)cells[i].fg.b;
        words[2] = ((uint32_t)cells[i].bg.r << 16) | ((uint32_t)cells[i].bg.g << 8) |
                   (uint32_t)cells[i].bg.b;
        words[3] = 0; /* flags : le C n'en a pas, le Rust le laisse à 0 */
        for (int w = 0; w < 4; ++w) {
            for (int b = 0; b < 4; ++b) {
                h ^= (uint64_t)((words[w] >> (8 * b)) & 0xFFu);
                h *= 0x100000001b3ULL;
            }
        }
    }
    return h;
}

/* Scène déterministe commune : deux triangles à profondeurs différentes. */
static void scene(T3Frame *f) {
    t3_begin(f, camera, NULL, NULL);
    t3_triangle(f, t3_vec(-1.17f, -0.77f, -3), t3_vec(1.28f, -0.61f, -3),
                t3_vec(-0.19f, 1.07f, -3), red);
    t3_triangle(f, t3_vec(-2.5f, 0.4f, -2.2f), t3_vec(-0.2f, -1.6f, -2.2f),
                t3_vec(1.6f, 0.9f, -2.2f), blue);
}

static void hud(T3Frame *f, int bottom) {
    t3_fill(f, -4, bottom, 9, 7, blue);
    t3_text(f, T3_BOTTOM_RIGHT, 1, 1, "HUD", blue, red);
    t3_text(f, T3_TOP_LEFT, -2, 0, "ABCDE", red, blue);
}

static void show(const char *label, const T3Frame *f) {
    printf("%s %016llx\n", label, (unsigned long long)hash_cells(f));
}

int main(void) {
    T3Frame *f = t3_create();
    if (!f || !t3_resize(f, 40, 20)) {
        t3_destroy(f);
        return 1;
    }

    scene(f);
    t3_resolve(f, T3_ASCII);
    show("ascii   40x20", f);

    scene(f);
    t3_resolve(f, T3_BRAILLE);
    show("braille 40x20", f);

    scene(f);
    t3_resolve(f, T3_ASCII);
    hud(f, 19);
    show("hud     40x20", f);

    if (!t3_resize(f, 23, 9)) {
        t3_destroy(f);
        return 1;
    }
    t3_begin(f, camera, NULL, NULL);
    t3_triangle(f, t3_vec(-2, -2, -1), t3_vec(2, -2, -1), t3_vec(0, 2, -1), red);
    t3_resolve(f, T3_ASCII);
    hud(f, 8);
    show("hud     23x9 ", f);

    t3_begin(f, camera, NULL, NULL);
    t3_triangle(f, t3_vec(-1.17f, -0.77f, -3), t3_vec(1.28f, -0.61f, -3),
                t3_vec(-0.19f, 1.07f, -3), red);
    t3_resolve(f, T3_BRAILLE);
    show("braille 23x9 ", f);

    t3_destroy(f);
    return 0;
}
