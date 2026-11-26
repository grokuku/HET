//! Tests d'intégration du binaire `het-probe` en mode non interactif (`--once`).
//!
//! Aucun TTY n'est requis : `--once` écrit une image ANSI truecolor sur stdout.

#![allow(clippy::expect_used)]

use std::process::{Command, Stdio};

fn het_probe(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_het-probe"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("exécution du binaire het-probe")
}

#[test]
fn once_mode_a_succeeds_and_emits_truecolor_and_hud() {
    let out = het_probe(&["--once", "--mode", "a", "--size", "40x12"]);
    assert!(out.status.success(), "code de sortie : {:?}", out.status);
    assert!(!out.stdout.is_empty(), "stdout ne doit pas être vide");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("\x1b["),
        "attendu des séquences ANSI truecolor"
    );
    assert!(text.contains("MODE A (full) 40x12"));
}

#[test]
fn once_mode_b_succeeds_and_mentions_half_block() {
    let out = het_probe(&["--once", "--mode", "b", "--size", "40x12"]);
    assert!(out.status.success(), "code de sortie : {:?}", out.status);
    assert!(!out.stdout.is_empty());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("MODE B (half) 40x24"));
    assert!(text.contains('▀'), "le mode half doit émettre U+2580");
}

#[test]
fn once_mode_c_succeeds_and_emits_braille_glyphs() {
    let out = het_probe(&["--once", "--mode", "c", "--size", "40x12"]);
    assert!(out.status.success(), "code de sortie : {:?}", out.status);
    assert!(!out.stdout.is_empty());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("MODE C (braille) 80x48"));
    // U+2800..=U+28FF : au moins un glyphe braille doit être présent.
    assert!(text.chars().any(|c| ('\u{2800}'..='\u{28FF}').contains(&c)));
}

#[test]
fn once_is_deterministic() {
    let a = het_probe(&["--once", "--mode", "b", "--size", "32x10"]);
    let b = het_probe(&["--once", "--mode", "b", "--size", "32x10"]);
    assert!(a.status.success() && b.status.success());
    assert_eq!(a.stdout, b.stdout, "--once doit être déterministe");
}

#[test]
fn help_exits_zero() {
    let out = het_probe(&["--help"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("--once"));
}

#[test]
fn unknown_option_exits_two() {
    let out = het_probe(&["--frobnicate"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn invalid_mode_exits_two() {
    let out = het_probe(&["--once", "--mode", "z"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn invalid_size_exits_two() {
    let out = het_probe(&["--once", "--size", "99999x0"]);
    assert_eq!(out.status.code(), Some(2));
}
