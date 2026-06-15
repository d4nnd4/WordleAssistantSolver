//! Feedback computation: given a guess and the true answer, produce the
//! per-position tile colors using standard Wordle rules (including correct
//! handling of duplicate letters).
//! ---------------------------------------------------------------------------
//! Words are represented as slices of small integer "symbol" ids (see
//! `game.rs`) rather than `char`s. 

// This is used for the tile color clues from Wordle
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Gray,
    Yellow,
    Green,
}

impl Tile {
    #[inline]
    fn digit(self) -> u32 {
        match self {
            Tile::Gray => 0,
            Tile::Yellow => 1,
            Tile::Green => 2,
        }
    }
}

pub type Pattern = u32;

/// The all-green pattern for a solved problem
#[inline]
#[allow(dead_code)] // used by tests 
pub fn all_green(len: usize) -> Pattern {
    // sum of 2 * 3^i for i in 0..len
    let mut p = 0u32;
    let mut mult = 1u32;
    for _ in 0..len {
        p += 2 * mult;
        mult *= 3;
    }
    p
}

/// Computes the packed feedback `Pattern` for `guess` against `answer`.
///
/// `counts` is a scratch buffer of length >= alphabet size, used to count
/// answer symbols. It is fully reset internally for the symbols it touches, so
/// the caller may reuse the same buffer across many calls without clearing.
///
/// Both slices must have the same length.
#[inline]
pub fn compute(guess: &[u8], answer: &[u8], counts: &mut [u16]) -> Pattern {
    debug_assert_eq!(guess.len(), answer.len());
    let n = guess.len();

    // First pass: mark greens and count the remaining (non-green) answer symbols.
    let mut tiles = [Tile::Gray; 20];
    for i in 0..n {
        if guess[i] == answer[i] {
            tiles[i] = Tile::Green;
        } else {
            counts[answer[i] as usize] += 1;
        }
    }

    // Second pass: assign yellows for non-green positions while symbols remain.
    for i in 0..n {
        if tiles[i] == Tile::Green {
            continue;
        }
        let s = guess[i] as usize;
        if counts[s] > 0 {
            tiles[i] = Tile::Yellow;
            counts[s] -= 1;
        }
    }

    // Reset the scratch buffer (only the entries we touched) so it's clean for the next call.
    for i in 0..n {
        if tiles[i] != Tile::Green {
            counts[answer[i] as usize] = 0;
        }
    }

    // Pack into base-3.
    let mut pattern = 0u32;
    let mut mult = 1u32;
    for i in 0..n {
        pattern += tiles[i].digit() * mult;
        mult *= 3;
    }
    pattern
}

/// Unpack a `Pattern` back into a vector of `Tile` (position 0 always first).
pub fn unpack(pattern: Pattern, len: usize) -> Vec<Tile> {
    let mut p = pattern;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        out.push(match p % 3 {
            0 => Tile::Gray,
            1 => Tile::Yellow,
            _ => Tile::Green,
        });
        p /= 3;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Helper: encode an ASCII word to symbol ids using a-z = 0..25.
    fn enc(w: &str) -> Vec<u8> {
        w.bytes().map(|b| b - b'a').collect()
    }

    fn pattern_str(guess: &str, answer: &str) -> String {
        let mut counts = vec![0u16; 256];
        let p = compute(&enc(guess), &enc(answer), &mut counts);
        unpack(p, guess.len())
            .into_iter()
            .map(|t| match t {
                Tile::Green => 'G',
                Tile::Yellow => 'Y',
                Tile::Gray => '.',
            })
            .collect()
    }

    #[test]
    fn all_correct() {
        assert_eq!(pattern_str("crane", "crane"), "GGGGG");
    }

    #[test]
    fn none_present() {
        assert_eq!(pattern_str("fghij", "abcde"), ".....");
    }

    #[test]
    fn simple_mix() {
        assert_eq!(pattern_str("stare", "slate"), "GYG.G");
    }

    #[test]
    fn duplicate_in_guess_single_in_answer() {
        assert_eq!(pattern_str("boobs", "abide"), "Y....");
    }

    #[test]
    fn duplicate_green_takes_priority() {
        assert_eq!(pattern_str("geese", "eerie"), ".GY.G");
    }

    #[test]
    fn scratch_buffer_is_reusable() {
        let mut counts = vec![0u16; 256];
        let p1 = compute(&enc("crane"), &enc("slate"), &mut counts);
        let p2 = compute(&enc("crane"), &enc("crane"), &mut counts);
        assert_eq!(p2, all_green(5));
        assert_ne!(p1, p2);
    }
}
