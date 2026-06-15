//! The solver core: an encoded word universe plus entropy-based ranking and
//! used for candidate filtering.

use crate::feedback::{self, Pattern};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub word: String,
    pub entropy: f64,
    pub possible_answer: bool,
}

pub struct Solver {
    pub length: usize,
    alphabet: Vec<char>,
    words: Vec<String>,
    encoded: Vec<Vec<u8>>,
    candidates: Vec<usize>,
    num_patterns: usize,
    probe_all: bool,
}

impl Solver {

    pub fn new<I, S>(words_iter: I, length: usize) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        if length == 0 || length > 15 {
            return Err(format!("word length must be between 1 and 15 (got {length})"));
        }

        let mut seen = std::collections::HashSet::new();
        let mut words: Vec<String> = Vec::new();
        for w in words_iter {
            let w = w.as_ref().trim().to_lowercase();
            if w.chars().count() == length && seen.insert(w.clone()) {
                words.push(w);
            }
        }
        if words.is_empty() {
            return Err(format!(
                "no words of length {length} found in the word list"
            ));
        }

        let mut char_to_id: HashMap<char, u8> = HashMap::new();
        let mut alphabet: Vec<char> = Vec::new();
        for w in &words {
            for c in w.chars() {
                if !char_to_id.contains_key(&c) {
                    let id = alphabet.len();
                    if id >= u8::MAX as usize {
                        return Err("alphabet too large (max 255 distinct symbols)".into());
                    }
                    char_to_id.insert(c, id as u8);
                    alphabet.push(c);
                }
            }
        }

        let encoded: Vec<Vec<u8>> = words
            .iter()
            .map(|w| w.chars().map(|c| char_to_id[&c]).collect())
            .collect();

        let candidates: Vec<usize> = (0..words.len()).collect();
        let num_patterns = 3usize.pow(length as u32);

        Ok(Solver {
            length,
            alphabet,
            words,
            encoded,
            candidates,
            num_patterns,
            probe_all: false,
        })
    }

    pub fn set_probe_all(&mut self, on: bool) {
        self.probe_all = on;
    }

    pub fn probe_all(&self) -> bool {
        self.probe_all
    }

    pub fn remaining(&self) -> usize {
        self.candidates.len()
    }

    pub fn snapshot(&self) -> Vec<usize> {
        self.candidates.clone()
    }

    pub fn restore(&mut self, snap: Vec<usize>) {
        self.candidates = snap;
    }

    pub fn reset(&mut self) {
        self.candidates = (0..self.words.len()).collect();
    }

    pub fn pool_size(&self) -> usize {
        self.words.len()
    }

    pub fn alphabet(&self) -> &[char] {
        &self.alphabet
    }

    pub fn candidate_words(&self) -> Vec<&str> {
        self.candidates.iter().map(|&i| self.words[i].as_str()).collect()
    }

    #[allow(dead_code)] // used by tests / public API
    pub fn is_known_word(&self, word: &str) -> bool {
        let w = word.to_lowercase();
        self.words.iter().any(|x| *x == w)
    }

    pub fn encode(&self, word: &str) -> Option<Vec<u8>> {
        let w = word.to_lowercase();
        if w.chars().count() != self.length {
            return None;
        }
        let mut out = Vec::with_capacity(self.length);
        for c in w.chars() {
            let id = self.alphabet.iter().position(|&a| a == c)?;
            out.push(id as u8);
        }
        Some(out)
    }

    pub fn apply(&mut self, guess: &[u8], pattern: Pattern) -> usize {
        let mut counts = vec![0u16; self.alphabet.len()];
        let encoded = &self.encoded;
        self.candidates
            .retain(|&i| feedback::compute(guess, &encoded[i], &mut counts) == pattern);
        self.candidates.len()
    }

    fn entropy_of(&self, guess: &[u8], hist: &mut [u32], counts: &mut [u16]) -> f64 {
        // Tally how many candidates fall into each feedback bucket.
        let mut touched: Vec<usize> = Vec::new();
        for &ci in &self.candidates {
            let p = feedback::compute(guess, &self.encoded[ci], counts) as usize;
            if hist[p] == 0 {
                touched.push(p);
            }
            hist[p] += 1;
        }

        let total = self.candidates.len() as f64;
        let mut entropy = 0.0f64;
        for &p in &touched {
            let c = hist[p] as f64;
            let prob = c / total;
            entropy -= prob * prob.log2();
            hist[p] = 0; // reset for next guess
        }
        entropy
    }

    /// Ranks guesses by expected information gain and return the top `n`.
    pub fn best_guesses(&self, n: usize) -> Vec<Suggestion> {
        if self.candidates.is_empty() {
            return Vec::new();
        }

        let candidate_set: std::collections::HashSet<usize> =
            self.candidates.iter().copied().collect();

        // Which words may be suggested as guesses.
        let guess_pool: Vec<usize> = if self.probe_all {
            (0..self.words.len()).collect()
        } else {
            self.candidates.clone()
        };

        let mut hist = vec![0u32; self.num_patterns];
        let mut counts = vec![0u16; self.alphabet.len()];

        let mut scored: Vec<Suggestion> = Vec::with_capacity(guess_pool.len());
        for gi in guess_pool {
            let e = self.entropy_of(&self.encoded[gi], &mut hist, &mut counts);
            scored.push(Suggestion {
                word: self.words[gi].clone(),
                entropy: e,
                possible_answer: candidate_set.contains(&gi),
            });
        }

        scored.sort_by(|a, b| {
            b.entropy
                .partial_cmp(&a.entropy)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.possible_answer.cmp(&a.possible_answer))
                .then(a.word.cmp(&b.word))
        });
        scored.truncate(n);
        scored
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Solver {
        Solver::new(
            ["crane", "slate", "trace", "blast", "ghost", "abide"],
            5,
        )
        .unwrap()
    }

    #[test]
    fn builds_and_counts() {
        let s = tiny();
        assert_eq!(s.length, 5);
        assert_eq!(s.pool_size(), 6);
        assert_eq!(s.remaining(), 6);
    }

    #[test]
    fn filtering_narrows_to_answer() {
        let words = include_str!("words.txt");
        let mut s = Solver::new(words.lines(), 5).unwrap();
        let answer = "vivid";
        assert!(s.is_known_word(answer));

        let answer_enc = s.encode(answer).unwrap();
        let mut counts = vec![0u16; s.alphabet().len()];

        let mut solved_in = None;
        for round in 1..=10 {
            let guess = s.best_guesses(1).pop().unwrap().word;
            let g_enc = s.encode(&guess).unwrap();
            let pat = crate::feedback::compute(&g_enc, &answer_enc, &mut counts);
            if guess == answer {
                solved_in = Some(round);
                break;
            }
            let rem = s.apply(&g_enc, pat);
            assert!(rem >= 1, "answer was wrongly filtered out");
            if s.remaining() == 1 {
                assert_eq!(s.candidate_words()[0], answer);
                solved_in = Some(round + 1);
                break;
            }
        }
        assert!(solved_in.is_some(), "failed to solve {answer}");
        assert!(solved_in.unwrap() <= 6, "took more than 6 guesses");
    }

    #[test]
    fn opening_entropy_is_reasonable() {
        let words = include_str!("words.txt");
        let s = Solver::new(words.lines(), 5).unwrap();
        let best = s.best_guesses(1).pop().unwrap();
        assert!(best.entropy > 4.0, "opener entropy too low: {}", best.entropy);
    }
}
