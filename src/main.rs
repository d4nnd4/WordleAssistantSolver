//! Run it, and on every turn it tells you the most informative word to guess.
//! You play that word (or any other) in the real game, type back the colors it
//! gave you, and the solver narrows the field until one word remains.
//! ---------------------------------------------------------------------------
//! It is not hard-wired to English Wordle: pass `--length` and `--words` to
//! point it at any fixed-length word-guessing game (e.g. a LoLdle champion clue
//! list). See `--help`.

mod feedback;
mod solver;

use feedback::Tile;
use solver::Solver;
use std::io::{self, BufRead, Write};

/// The built-in English 5-letter dictionary.
const DEFAULT_WORDS: &str = include_str!("words.txt");

struct Config {
    length: usize,
    top: usize,
    words_path: Option<String>,
    probe_all: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            length: 5,
            top: 10,
            words_path: None,
            probe_all: false,
        }
    }
}

fn print_help() {
    println!(
        r#"Wordle Solver — entropy-based interactive solver

USAGE:
    wordle-solver [OPTIONS]

OPTIONS:
    -l, --length <N>     Word length (default: 5)
    -t, --top <N>        How many suggestions to show each turn (default: 10)
    -w, --words <FILE>   Use a custom dictionary (one word per line) instead of
                         the built-in English list. Combine with --length for
                         other games (e.g. a LoLdle champion clue list in a future implementation).
        --probe-all      Also rank words that can no longer be the answer as
                         guesses (pure information probes). Off by default, so
                         every suggestion is a word that fits the clues. Toggle
                         at any time with the `probe` command.
    -h, --help           Show this help.

DURING PLAY, each turn:
    1. The solver prints its top suggestions, best first, with the expected
       information (in bits) each would reveal.
    2. Play a word in the real game and read its colors.
    3. Type:   <word> <colors>
       where <colors> is one character per tile:
           g = green   (right letter, right spot)
           y = yellow  (right letter, wrong spot)
           x = gray    (letter not in the word)   [., _, b also accepted]
       e.g.    crane gyxxx

COMMANDS:
    list        Show the words still possible.
    probe       Toggle probing with non-answer words on/off.
    undo        Undo the last guess.
    reset       Start a fresh puzzle (keep the same dictionary).
    help        Show this message.
    quit        Exit (also: exit, or Ctrl-D)."#
    );
}

fn print_help_and_exit() -> ! {
    print_help();
    std::process::exit(0);
}

fn parse_args() -> Config {
    let mut cfg = Config::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => print_help_and_exit(),
            "-l" | "--length" => {
                let v = args.next().unwrap_or_else(|| fail("--length needs a value"));
                cfg.length = v.parse().unwrap_or_else(|_| fail("--length must be a number"));
            }
            "-t" | "--top" => {
                let v = args.next().unwrap_or_else(|| fail("--top needs a value"));
                cfg.top = v.parse().unwrap_or_else(|_| fail("--top must be a number"));
            }
            "-w" | "--words" => {
                cfg.words_path =
                    Some(args.next().unwrap_or_else(|| fail("--words needs a file path")));
            }
            "--probe-all" => cfg.probe_all = true,
            other => fail(&format!("unknown argument: {other} (try --help)")),
        }
    }
    cfg
}

fn fail(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(2);
}

/// The solver is built from either a custom file or an embedded list.
fn build_solver(cfg: &Config) -> Result<Solver, String> {
    match &cfg.words_path {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("could not read '{path}': {e}"))?;
            Solver::new(text.lines(), cfg.length)
        }
        None => Solver::new(DEFAULT_WORDS.lines(), cfg.length),
    }
}

/// Parse a `colors` string (e.g. "gyxxx") into a feedback pattern of the given length. it returns an error message on bad input.
fn parse_colors(s: &str, length: usize) -> Result<feedback::Pattern, String> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() != length {
        return Err(format!(
            "expected {length} color letters, got {}",
            chars.len()
        ));
    }
    let mut tiles = Vec::with_capacity(length);
    for c in chars {
        let t = match c.to_ascii_lowercase() {
            'g' => Tile::Green,
            'y' => Tile::Yellow,
            'x' | '.' | '_' | 'b' | '-' => Tile::Gray,
            other => {
                return Err(format!(
                    "'{other}' is not a valid color (use g / y / x)"
                ))
            }
        };
        tiles.push(t);
    }
    // Pack base-3.
    let mut p = 0u32;
    let mut mult = 1u32;
    for t in tiles {
        let d = match t {
            Tile::Gray => 0,
            Tile::Yellow => 1,
            Tile::Green => 2,
        };
        p += d * mult;
        mult *= 3;
    }
    Ok(p)
}

fn render_feedback(word: &str, pattern: feedback::Pattern, length: usize) -> String {
    let tiles = feedback::unpack(pattern, length);
    word.chars()
        .zip(tiles)
        .map(|(c, t)| match t {
            Tile::Green => format!("[{}]", c.to_ascii_uppercase()),
            Tile::Yellow => format!("({})", c.to_ascii_uppercase()),
            Tile::Gray => format!(" {} ", c.to_ascii_lowercase()),
        })
        .collect::<Vec<_>>()
        .join("")
}

fn print_suggestions(solver: &Solver, top: usize) {
    let rem = solver.remaining();
    if rem == 0 {
        println!("\nNo words left — the feedback so far is contradictory.");
        println!("Use `undo` to step back, or `reset` to start over.");
        return;
    }
    if rem == 1 {
        let w = solver.candidate_words()[0].to_string();
        println!("\n*** The answer is: {} ***", w.to_uppercase());
        println!("(Type `reset` for a new puzzle, or `quit` to exit.)");
        return;
    }

    println!("\n{rem} possible words remain. Best guesses:");
    let sugg = solver.best_guesses(top);
    for (i, s) in sugg.iter().enumerate() {
        let marker = if solver.probe_all() {
            if s.possible_answer {
                "*"
            } else {
                " "
            }
        } else {
            " "
        };
        println!(
            "  {:>2}. {} {:<width$}  {:>5.2} bits",
            i + 1,
            marker,
            s.word,
            s.entropy,
            width = solver.length + 1
        );
    }
    if solver.probe_all() {
        println!("  (* = also a possible answer)");
    }
}

fn main() {
    let cfg = parse_args();

    let mut solver = match build_solver(&cfg) {
        Ok(s) => s,
        Err(e) => fail(&e),
    };
    solver.set_probe_all(cfg.probe_all);

    println!("=== Wordle Solver ===");
    println!(
        "Loaded {} words of length {} (alphabet: {} symbols).",
        solver.pool_size(),
        solver.length,
        solver.alphabet().len()
    );
    println!(
        "Suggestions: {}.",
        if solver.probe_all() {
            "all words ranked as probes (`probe` to switch to clue-fitting only)"
        } else {
            "only words that fit the clues (`probe` to also rank non-answer probes)"
        }
    );
    println!("Type `help` for instructions. Ctrl-D or `quit` to exit.\n");

    // History of candidate snapshots for `undo`.
    let mut history: Vec<Vec<usize>> = Vec::new();

    print_suggestions(&solver, cfg.top);

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();

    loop {
        print!("\n> ");
        let _ = io::stdout().flush();

        let line = match lines.next() {
            Some(Ok(l)) => l,
            Some(Err(_)) | None => {
                println!("\nGoodbye.");
                break;
            }
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let lower = line.to_lowercase();
        match lower.as_str() {
            "quit" | "exit" | "q" => {
                println!("Goodbye.");
                break;
            }
            "help" | "h" | "?" => {
                print_help();
                continue;
            }
            "list" | "ls" => {
                let mut words = solver.candidate_words();
                words.sort_unstable();
                println!("{} possible words:", words.len());
                for chunk in words.chunks(10) {
                    println!("  {}", chunk.join("  "));
                }
                continue;
            }
            "probe" => {
                let now = !solver.probe_all();
                solver.set_probe_all(now);
                println!(
                    "Probe mode {}. Suggestions now: {}.",
                    if now { "ON" } else { "OFF" },
                    if now {
                        "all words ranked by information (may include non-answers)"
                    } else {
                        "only words that fit the clues"
                    }
                );
                print_suggestions(&solver, cfg.top);
                continue;
            }
            "reset" => {
                history.clear();
                solver.reset();
                println!("Puzzle reset.");
                print_suggestions(&solver, cfg.top);
                continue;
            }
            "undo" | "back" => {
                match history.pop() {
                    Some(prev) => {
                        solver.restore(prev);
                        println!("Undid last guess.");
                    }
                    None => println!("Nothing to undo."),
                }
                print_suggestions(&solver, cfg.top);
                continue;
            }
            _ => {}
        }

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() != 2 {
            println!("Enter:  <word> <colors>   e.g.  crane gyxxx   (or `help`)");
            continue;
        }
        let guess = parts[0].to_lowercase();
        let colors = parts[1];

        let guess_enc = match solver.encode(&guess) {
            Some(e) => e,
            None => {
                println!(
                    "'{guess}' isn't a length-{} word over the loaded alphabet. \
                     Try another, or `reset`.",
                    solver.length
                );
                continue;
            }
        };

        let pattern = match parse_colors(colors, solver.length) {
            Ok(p) => p,
            Err(e) => {
                println!("Bad colors: {e}");
                continue;
            }
        };

        history.push(solver.snapshot());
        let rem = solver.apply(&guess_enc, pattern);
        println!("Played:  {}", render_feedback(&guess, pattern, solver.length));
        let _ = rem;

        print_suggestions(&solver, cfg.top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_parse_ok() {
        let p = parse_colors("gyxxx", 5).unwrap();
        let tiles = feedback::unpack(p, 5);
        assert_eq!(tiles[0], Tile::Green);
        assert_eq!(tiles[1], Tile::Yellow);
        assert_eq!(tiles[2], Tile::Gray);
    }

    #[test]
    fn colors_reject_wrong_length() {
        assert!(parse_colors("ggg", 5).is_err());
    }

    #[test]
    fn colors_reject_bad_char() {
        assert!(parse_colors("ggzgg", 5).is_err());
    }

    #[test]
    fn gray_aliases_accepted() {
        assert!(parse_colors("....." , 5).is_ok());
        assert!(parse_colors("bbbbb", 5).is_ok());
    }
}
