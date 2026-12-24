//! Integration tests: run the compiled binary as `chess-engine perft <depth> <fen>`
//! and compare the "Nodes searched: N" line against known-good perft values.
//!
//! All tests are #[ignore] until perft works. Once it does, run them with:
//!   cargo test --release -- --ignored
//! (release mode matters: depth 5 on the start position is slow in debug builds.)

use std::process::Command;

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Run `chess-engine perft <depth> <fen>` and parse the "Nodes searched:" line.
fn run_perft(fen: &str, depth: u32) -> u64 {
    let out = Command::new(env!("CARGO_BIN_EXE_chess-engine"))
        .args(["perft", &depth.to_string(), fen])
        .output()
        .expect("failed to run engine binary");
    assert!(
        out.status.success(),
        "engine failed (fen={fen}, depth={depth}): {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .lines()
        .find_map(|l| l.strip_prefix("Nodes searched:"))
        .unwrap_or_else(|| panic!("no 'Nodes searched:' line in output:\n{stdout}"))
        .trim()
        .parse()
        .expect("could not parse node count")
}

/// Check each (depth, expected) pair for a position.
fn check(fen: &str, expected: &[(u32, u64)]) {
    for &(depth, nodes) in expected {
        assert_eq!(
            run_perft(fen, depth),
            nodes,
            "perft mismatch: fen={fen} depth={depth}"
        );
    }
}

#[test]
#[ignore]
fn perft_start_position() {
    check(
        START,
        &[(1, 20), (2, 400), (3, 8902), (4, 197_281), (5, 4_865_609)],
    );
}

#[test]
#[ignore]
fn perft_kiwipete() {
    check(
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -",
        &[(1, 48), (2, 2039), (3, 97_862), (4, 4_085_603)],
    );
}

#[test]
#[ignore]
fn perft_position_3() {
    check(
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -",
        &[(1, 14), (2, 191), (3, 2812), (4, 43_238)],
    );
}

#[test]
#[ignore]
fn perft_position_4() {
    check(
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        &[(1, 6), (2, 264), (3, 9467)],
    );
}

#[test]
#[ignore]
fn perft_position_5() {
    check(
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        &[(1, 44), (2, 1486), (3, 62_379), (4, 2_103_487)],
    );
}

#[test]
#[ignore]
fn perft_position_6() {
    check(
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        &[(1, 46), (2, 2079), (3, 89_890)],
    );
}
