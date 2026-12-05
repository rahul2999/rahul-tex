//! Liang's pattern algorithm for the bundled US English tables.
use std::collections::HashMap;
use std::sync::OnceLock;

const TABLES: &str = include_str!("../assets/hyphenation/hyphen.tex");

pub fn notice() -> &'static str {
    TABLES
        .split_once("\\patterns{")
        .expect("bundled pattern table")
        .0
        .trim_end()
}

struct Dictionary {
    patterns: HashMap<Vec<u8>, Vec<u8>>,
    exceptions: HashMap<Vec<u8>, Vec<usize>>,
    longest: usize,
}

impl Dictionary {
    fn load() -> Self {
        let mut dictionary = Self {
            patterns: HashMap::new(),
            exceptions: HashMap::new(),
            longest: 0,
        };
        let mut exceptions = false;
        for line in TABLES.lines() {
            let entry = line.split('%').next().unwrap_or("").trim();
            match entry {
                "" | "}" | "\\patterns{" => continue,
                "\\hyphenation{" => exceptions = true,
                _ if exceptions => {
                    let mut word = Vec::new();
                    let mut positions = Vec::new();
                    for c in entry.bytes() {
                        if c == b'-' {
                            positions.push(word.len());
                        } else {
                            word.push(c);
                        }
                    }
                    dictionary.exceptions.insert(word, positions);
                }
                _ => {
                    let mut letters = Vec::new();
                    let mut weights = vec![0];
                    for c in entry.bytes() {
                        if c.is_ascii_digit() {
                            weights[letters.len()] = c - b'0';
                        } else {
                            letters.push(c);
                            weights.push(0);
                        }
                    }
                    dictionary.longest = dictionary.longest.max(letters.len());
                    dictionary.patterns.insert(letters, weights);
                }
            }
        }
        dictionary
    }

    fn positions(&self, word: &[u8]) -> Vec<usize> {
        if let Some(exact) = self.exceptions.get(word) {
            return exact.clone();
        }
        // Dot anchors match a word boundary. Overlapping patterns compete by
        // taking the highest weight at each position; odd weights permit a break.
        let mut padded = Vec::with_capacity(word.len() + 2);
        padded.push(b'.');
        padded.extend_from_slice(word);
        padded.push(b'.');
        let mut scores = vec![0; padded.len() + 1];
        for start in 0..padded.len() {
            for len in 1..=self.longest.min(padded.len() - start) {
                if let Some(weights) = self.patterns.get(&padded[start..start + len]) {
                    for (score, weight) in scores[start..].iter_mut().zip(weights) {
                        *score = (*score).max(*weight);
                    }
                }
            }
        }
        (2..=word.len() - 3)
            .filter(|&i| scores[i + 1] % 2 == 1)
            .collect()
    }
}

pub fn positions(word: &[u8]) -> Vec<usize> {
    if word.len() < 5 {
        return Vec::new();
    }
    static ENGLISH: OnceLock<Dictionary> = OnceLock::new();
    ENGLISH.get_or_init(Dictionary::load).positions(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exceptions_override_patterns_and_short_words_stay_whole() {
        assert_eq!(positions(b"obligatory"), vec![5, 6]);
        assert!(positions(b"projects").is_empty());
        assert!(positions(b"ink").is_empty());
    }
}
