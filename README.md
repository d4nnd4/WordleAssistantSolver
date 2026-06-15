# Wordle Solver

This is an entropy-based Wordle solver in Rust with an interactive REPL. It tells you
the most informative word to guess on every turn, you feed back the colors the
game gave you, so it narrows the field until one word is left. It stays open so
you can solve puzzle after puzzle in one session.

PD: 3Blue1Brown's video on his Wordle solver was used as a reference for this project.

It is **not a strictly to English Wordle** — point it at any fixed-length,
letter-feedback word game with `--length` and `--words`. You might feed the `word.txt` 
words form other languages, and it should work too!

## How it works

On each turn the solver scores words by expected information gain: for a guess 
it partitions the remaining possible answers by the color pattern they would produce,
then measures how evenly that splits the field. The guess that, on average, cuts the remaining possibilities down the
most is ranked first. After you enter the real colors, every answer inconsistent
with that feedback is discarded.

By default the solver only suggests **words that still fit every clue**, so each
suggestion is a valid play that could win the turn. (Ranking all dictionary
words — including ones that can no longer be the answer — can occasionally split
a large field slightly better, but in the endgame it's strictly worse: a word
that can't be the answer can never win this turn. Enable it with `--probe-all`
or the `probe` command if you need to.)

Duplicate letters follow exact Wordle's rules: greens are assigned first, then
yellows are handed out only while unmatched copies of a letter remain in the
answer.

## Build & run

Requires the Rust toolchain (`cargo`). From this folder:

```bash
cargo run --release
```

(Using `--release` is suggested; the first suggestion scans the whole dictionary and is much
faster optimized.)

## Playing

Each turn the solver prints its top suggestions with the bits of information
each is expected to reveal, e.g.:

```
4389 possible words remain. Best guesses:
   1.   slargest   ...   6.12 bits
   ...
```

Play one in the real game, read the colors, and type the word followed by the
colors — one character per tile:

- `g` = green (right letter, right spot)
- `y` = yellow (right letter, wrong spot)
- `x` = gray (letter not in the word) — `.`, `_`, `-`, `b` also accepted

```
> arise gyxxx
```

A `*` next to a suggestion means that word is itself still a possible answer.

### Commands

| Command | Action |
|---------|--------|
| `list`  | Show the words still possible |
| `probe` | Toggle ranking non-answer words as information probes |
| `undo`  | Undo the last guess |
| `reset` | Start a fresh puzzle (same dictionary) |
| `help`  | Show instructions |
| `quit`  | Exit (also `exit`, or Ctrl-D) |

## Other games / custom dictionaries

Pass your own word list (one word per line) and word length:

```bash
# bundled example: 5-letter animals
cargo run --release -- --words examples/animals5.txt

# a 6-letter game with your own list
cargo run --release -- --length 6 --words my_words.txt
```

Options: `--length <N>` (default 5), `--top <N>` suggestions per turn
(default 10), `--words <FILE>`, `--probe-all` (rank non-answer probes too).

### A note on LoLdle

I have an implementation on mind for *Loldle*. But as said game isn't letter
based, as the guesses are based on clues related to a character, this implementation
takes more time and effort to make.

## Project layout

```
src/feedback.rs   Color computation (duplicate-aware) + pattern packing
src/solver.rs     Word encoding, entropy ranking, candidate filtering
src/main.rs       CLI args + interactive REPL
src/words.txt     Built-in 4,389-word English 5-letter dictionary
examples/         Sample custom dictionary
```

The built-in dictionary is a starter set of real 5-letter words. For tournament
play you can drop in the official Wordle answer/guess lists via `--words`.

## Tests

```bash
cargo test
```

Covers duplicate-letter feedback edge cases, color parsing, scratch-buffer
reuse, and an end-to-end solve that must finish in ≤ 6 guesses.

## How to exit the game

Type `quit` once you're done using the tool.