//! # het-probe — sonde visuelle HET
//!
//! Affiche une grille de pixels de test dans le terminal selon trois modes de
//! rastérisation, commutables au clavier, pour juger à l'œil le rendu « grille de
//! pixels » du moteur :
//!
//! | Mode | Touches | Rendu                                                     |
//! | ---- | ------- | --------------------------------------------------------- |
//! | A    | `1`     | 1 px = 1 cellule, fond de cellule = couleur du pixel      |
//! | B    | `2`     | 1 px = ½ cellule, `▀` : fg = pixel du haut, bg = bas      |
//! | C    | `3`     | 1 px = 1 point braille (cellule 2×4), fond noir           |
//!
//! `Tab` cycle les modes, `q` / `Q` quittent (Ctrl-C aussi, via les signaux de
//! `het-term`). Note : `Échap` n'est pas délivré par `het-term` (la séquence est
//! absorbée par la machine à états d'échappement, comme dans le C d'origine) —
//! utilisez `q`.
//!
//! Mode non interactif : `het-probe --once --mode a|b|c [--size 120x40]` écrit une
//! image ANSI truecolor sur `stdout` et sort (code 0). `--help` affiche l'usage.
//!
//! Codes de sortie : 0 succès, 1 erreur d'exécution, 2 erreur d'usage.

use std::io::{self, Write as _};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use het_app::{FrameMetrics, KeyCode, PresentConfig, PresentOutcome, Presenter};
use het_core::{CellBuffer, Palette};
use het_term::{AlternateScreen, TerminalPresenter};

mod probe;

use probe::{draw_hud, hud_line, paint_scene, rasterize, ProbeMode};

/// Temps logique figé pour `--once` (rectangle défilant visible à l'écran).
const ONCE_TIME_SECS: f32 = 2.0;
/// Cadence cible de la boucle interactive.
const FRAME_TIME: Duration = Duration::from_micros(16_667); // ~60 Hz
/// Taille par défaut de `--once`.
const DEFAULT_SIZE: (i32, i32) = (120, 40);

const USAGE: &str = "\
het-probe — sonde visuelle HET (grille de pixels de test)

USAGE:
    het-probe [--once [--mode a|b|c] [--size COLSxLIGNES]]
    het-probe --help

OPTIONS:
    --once          Rend une image et sort (pas besoin de terminal).
    --mode <m>      Mode initial / de rendu : a (full), b (half), c (braille).
                    Défaut : a.
    --size <c>x<l>  Taille de la grille en cellules pour --once. Défaut : 120x40.
    --help, -h      Affiche cette aide et sort (code 0).

INTERACTIF (sans --once, dans un terminal) :
    1 / 2 / 3       Mode full / half / braille
    Tab             Cycle full -> half -> braille
    q, Q            Quitter (Ctrl-C fonctionne aussi ; Échap n'est pas
                    délivré par het-term — voir README/aide en ligne)
    La taille est relue à chaque frame : redimensionner la fenêtre reflow la grille.

CODES DE SORTIE:
    0  succès        1  erreur d'exécution        2  erreur d'usage
";

/// Arguments de la ligne de commande.
#[derive(Clone, Copy, Debug)]
struct Cli {
    once: bool,
    mode: ProbeMode,
    size: (i32, i32),
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            once: false,
            mode: ProbeMode::Full,
            size: DEFAULT_SIZE,
        }
    }
}

/// Résultat de l'analyse des arguments.
enum Parsed {
    /// Lancer le programme avec ces options.
    Run(Cli),
    /// `--help` : afficher l'aide et sortir avec le code 0.
    Help,
}

/// Analyse les arguments (à la main, pas de dépendance CLI).
///
/// # Errors
/// Retourne un message d'usage si un argument est inconnu ou mal formé.
fn parse_args(args: &[String]) -> Result<Parsed, String> {
    let mut cli = Cli::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let (flag, inline_value) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v)),
            None => (arg.as_str(), None),
        };
        // Lit la valeur d'une option, en ligne (--opt=v) ou au rang suivant.
        let take_value = |i: &mut usize| -> Result<String, String> {
            if let Some(v) = inline_value {
                return Ok(v.to_string());
            }
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| format!("option {flag} : valeur manquante"))
        };
        match flag {
            "--help" | "-h" | "help" => return Ok(Parsed::Help),
            "--once" => cli.once = true,
            "--mode" => {
                let v = take_value(&mut i)?;
                cli.mode = ProbeMode::from_flag(&v)
                    .ok_or_else(|| format!("--mode : '{v}' invalide (attendu a|b|c)"))?;
            }
            "--size" => {
                let v = take_value(&mut i)?;
                cli.size = parse_size(&v)?;
            }
            other => return Err(format!("option inconnue : {other}")),
        }
        i += 1;
    }
    Ok(Parsed::Run(cli))
}

/// Analyse `COLSxLIGNES` (ex. `120x40`).
fn parse_size(s: &str) -> Result<(i32, i32), String> {
    let (w, h) = s
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("--size : '{s}' invalide (format attendu 120x40)"))?;
    let parse_dim = |part: &str, what: &str| -> Result<i32, String> {
        let v: i32 = part
            .trim()
            .parse()
            .map_err(|_| format!("--size : {what} '{part}' n'est pas un entier"))?;
        if !(1..=4096).contains(&v) {
            return Err(format!("--size : {what} hors limites (1..=4096)"));
        }
        Ok(v)
    };
    let cols = parse_dim(w, "colonnes")?;
    let rows = parse_dim(h, "lignes")?;
    if i64::from(cols) * i64::from(rows) > 1_000_000 {
        return Err(format!(
            "--size : {cols}x{rows} dépasse le budget de 1 000 000 de cellules"
        ));
    }
    Ok((cols, rows))
}

/// État de rendu réutilisé d'une frame à l'autre (aucune allocation stable
/// après la première frame, sauf à la création / au redimensionnement).
struct Frame {
    buf: Option<CellBuffer>,
    px: Vec<u32>,
    hud: String,
}

impl Frame {
    fn new() -> Self {
        Self {
            buf: None,
            px: Vec::new(),
            hud: String::with_capacity(96),
        }
    }

    /// Repeint la scène dans le buffer. Réalloue seulement si les dimensions changent.
    fn render(
        &mut self,
        cols: i32,
        rows: i32,
        mode: ProbeMode,
        t: f32,
    ) -> Result<&CellBuffer, String> {
        let (lw, lh) = mode.logical_size(cols, rows);
        let (lw, lh) = (
            usize::try_from(lw).map_err(|_| "largeur logique négative".to_string())?,
            usize::try_from(lh).map_err(|_| "hauteur logique négative".to_string())?,
        );

        let need_new = self
            .buf
            .as_ref()
            .map_or(true, |b| b.cols() != cols || b.rows() != rows);
        if need_new {
            self.buf = Some(
                CellBuffer::new(cols, rows).map_err(|e| format!("grille {cols}x{rows} : {e}"))?,
            );
        }
        let Some(buf) = self.buf.as_mut() else {
            return Err("buffer interne manquant".to_string());
        };

        // Pixels logiques : réallocation seulement si la taille change.
        self.px.resize(lw * lh, 0);
        paint_scene(&mut self.px, lw, lh, mode.hud_reserve_rows(), t);
        rasterize(buf, &self.px, lw, lh, mode);

        // HUD (dernière ligne de cellules).
        self.hud.clear();
        let _ = hud_line(mode, lw as i32, lh as i32, &mut self.hud);
        draw_hud(buf, &self.hud);
        Ok(buf)
    }
}

/// `--once` : rend une image ANSI truecolor sur stdout et sort. Aucun TTY requis.
fn run_once(mode: ProbeMode, size: (i32, i32)) -> Result<(), String> {
    let mut frame = Frame::new();
    let buf = frame.render(size.0, size.1, mode, ONCE_TIME_SECS)?;
    let stdout = io::stdout();
    let mut out = stdout.lock();
    match het_term::snapshot(&mut out, buf, Palette::Rgb) {
        Ok(_) => {}
        // Tuyau fermé en amont (ex. `het-probe --once | head`) : sortie silencieuse.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
        Err(e) => return Err(format!("écriture ANSI : {e}")),
    }
    match out.flush() {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(format!("flush stdout : {e}")),
    }
}

/// Boucle interactive : écran alterné + mode brut + ~60 Hz.
fn run_live(initial_mode: ProbeMode) -> Result<(), String> {
    let mut session = AlternateScreen::open().map_err(|e| e.to_string())?;

    let (mut cols, mut rows) = session.size().unwrap_or((80, 24));
    let mut presenter = TerminalPresenter::new(io::stdout());
    presenter
        .configure(PresentConfig::default())
        .map_err(|e| format!("présentation : {e}"))?;
    presenter.invalidate();

    let mut frame = Frame::new();
    let mut mode = initial_mode;
    let mut metrics = FrameMetrics::default();
    let start = Instant::now();

    loop {
        session.handle_suspend();
        if session.take_resumed() {
            presenter.invalidate();
        }
        if !session.running() {
            break;
        }
        let frame_start = Instant::now();

        // Clavier.
        let mut quit = false;
        while let Some(key) = session.poll_key() {
            match key {
                KeyCode::Char('1') => mode = ProbeMode::Full,
                KeyCode::Char('2') => mode = ProbeMode::Half,
                KeyCode::Char('3') => mode = ProbeMode::Braille,
                KeyCode::Tab => mode = mode.next(),
                // Échap n'est jamais émis par het-term (séquence absorbée par le
                // décodeur, comme dans le C) — on garde le bras pour le jour où il
                // le sera. Ctrl-C passe par les signaux (session.running() == false).
                KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => quit = true,
                _ => {}
            }
        }
        if quit || !session.running() {
            break;
        }

        // Redimensionnement relu à chaque frame.
        if let Some((c, r)) = session.size() {
            if (c, r) != (cols, rows) {
                cols = c;
                rows = r;
                presenter.invalidate();
            }
        }

        let t = start.elapsed().as_secs_f32();
        let buf = frame
            .render(cols, rows, mode, t)
            .map_err(|e| e.to_string())?;
        match presenter.present(buf, &mut [], &mut metrics) {
            Ok(PresentOutcome::Presented { .. } | PresentOutcome::Skipped) => {}
            Ok(PresentOutcome::Lost) => return Err("terminal perdu".to_string()),
            Err(e) => return Err(format!("présentation : {e}")),
        }

        // ~60 Hz.
        let work = frame_start.elapsed();
        if work < FRAME_TIME {
            std::thread::sleep(FRAME_TIME - work);
        }
    }

    session.close();
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_args(&args) {
        Ok(Parsed::Help) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Run(cli)) => cli,
        Err(msg) => {
            eprintln!("{msg}");
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    let result = if cli.once {
        run_once(cli.mode, cli.size)
    } else {
        run_live(cli.mode)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("het-probe : {msg}");
            ExitCode::FAILURE
        }
    }
}
