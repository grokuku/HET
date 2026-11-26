# Oracle C GELÉ de HET — ne pas modifier les sources (voir README.md).
# Compilation à la demande uniquement (aucune cible n'est appelée par la CI Rust) :
#   make         binaire de démo ./astre
#   make check   tests C (tests/render.c)
#   make golden  imprime les 5 hashes FNV de l'oracle (à comparer aux goldens Rust)
#   make clean   supprime les artefacts (également ignorés par .gitignore)

CC ?= cc
CFLAGS ?= -O2
CFLAGS += -std=c99 -Wall -Wextra -Wpedantic
LDLIBS += -lm

astre: demo.o demo_scene.o term3d.o terminal.o
	$(CC) $(LDFLAGS) $^ $(LDLIBS) -o $@

demo.o: demo.c demo_scene.h terminal.h term3d.h
demo_scene.o: demo_scene.c demo_scene.h term3d.h
term3d.o: term3d.c term3d.h
terminal.o: terminal.c terminal.h term3d.h

.PHONY: check golden clean
check: tests/render
	./tests/render

tests/render: tests/render.c term3d.o term3d.h
	$(CC) $(CPPFLAGS) $(CFLAGS) $(LDFLAGS) tests/render.c term3d.o $(LDLIBS) -o $@

# Régénération des goldens : les 5 hashes imprimés doivent être IDENTIQUES aux
# constantes de crates/het-core/tests/golden_c_parity.rs. Un écart = régression Rust.
golden: tests/golden
	./tests/golden

tests/golden: tests/golden.c term3d.o term3d.h
	$(CC) $(CPPFLAGS) $(CFLAGS) $(LDFLAGS) tests/golden.c term3d.o $(LDLIBS) -o $@

clean:
	$(RM) astre *.o tests/render tests/golden

WIN_CC ?= gcc

astre.exe: demo.c demo_scene.c term3d.c terminal.c demo_scene.h terminal.h term3d.h
	$(WIN_CC) $(CPPFLAGS) $(CFLAGS) $(LDFLAGS) -static $(filter %.c,$^) $(LDLIBS) -o $@
