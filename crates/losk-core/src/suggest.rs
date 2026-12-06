//! Typing suggestions: completions for the word being typed, shown above
//! the keys like the macOS Accessibility Keyboard does.
//!
//! losk can only see what is typed through it, so the current word is
//! rebuilt from its own key presses and forgotten whenever the cursor may
//! have moved.

use std::collections::HashMap;

/// Common English words, most frequent first.
const WORDS: &str = include_str!("words.txt");

/// What a key press does to the text being typed.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TextEffect {
    /// A printable character.
    Char(char),
    /// Deletes the character before the cursor.
    Backspace,
    /// Space, return or tab: the word is finished.
    WordBreak,
    /// Anything that may move the cursor or change text unpredictably.
    Reset,
    /// No effect on text (modifiers, fn, caps lock…).
    None,
}

/// Builds the current word and suggests completions for it.
#[derive(Clone, Debug)]
pub struct Suggester {
    dictionary: Vec<&'static str>,
    /// How often the user finished each word with losk.
    learned: HashMap<String, u32>,
    current: String,
}

impl Default for Suggester {
    fn default() -> Self {
        Self::new()
    }
}

impl Suggester {
    pub fn new() -> Self {
        let mut seen = std::collections::HashSet::new();
        let dictionary = WORDS
            .split_whitespace()
            .filter(|word| seen.insert(*word))
            .collect();
        Self {
            dictionary,
            learned: HashMap::new(),
            current: String::new(),
        }
    }

    /// The partial word before the cursor.
    pub fn current(&self) -> &str {
        &self.current
    }

    pub fn apply(&mut self, effect: TextEffect) {
        match effect {
            // An apostrophe only belongs to a word inside it ("don't");
            // before a word it is an opening quote.
            TextEffect::Char('\'') if self.current.is_empty() => {}
            TextEffect::Char(c) if is_word_char(c) => self.current.push(c),
            TextEffect::Char(_) | TextEffect::WordBreak => self.finish_word(),
            TextEffect::Backspace => {
                self.current.pop();
            }
            TextEffect::Reset => self.current.clear(),
            TextEffect::None => {}
        }
    }

    fn finish_word(&mut self) {
        let word = std::mem::take(&mut self.current).to_lowercase();
        // A trailing apostrophe closes a quote or marks a plural possessive.
        let word = word.trim_end_matches('\'').to_owned();
        if word.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
            *self.learned.entry(word).or_default() += 1;
        }
    }

    /// Up to `limit` completions for the current word, best first, in the
    /// case the user started typing in.
    pub fn suggestions(&self, limit: usize) -> Vec<String> {
        if limit == 0 || self.current.is_empty() {
            return Vec::new();
        }
        let prefix = self.current.to_lowercase();
        let mut learned: Vec<(&str, u32)> = self
            .learned
            .iter()
            .filter(|(word, _)| word.starts_with(&prefix) && **word != prefix)
            .map(|(word, count)| (word.as_str(), *count))
            .collect();
        learned.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));

        let mut out: Vec<String> = Vec::new();
        let candidates = learned.into_iter().map(|(word, _)| word).chain(
            self.dictionary
                .iter()
                .copied()
                .filter(|word| word.starts_with(&prefix) && *word != prefix),
        );
        for word in candidates {
            let word = self.complete(word, &prefix);
            if !out.contains(&word) {
                out.push(word);
            }
            if out.len() == limit {
                break;
            }
        }
        out
    }

    /// `word` (which starts with the lowercased `prefix`) as it would read
    /// after completing what was typed: the typed text exactly as typed,
    /// then the rest of the word, in capitals if the user is typing in
    /// capitals. Built from the typed text, so the shown word is exactly
    /// what accepting it leaves in the app.
    fn complete(&self, word: &str, prefix: &str) -> String {
        let rest = word.strip_prefix(prefix).unwrap_or_default();
        let letters: Vec<char> = self.current.chars().filter(|c| c.is_alphabetic()).collect();
        if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
            self.current.clone() + &rest.to_uppercase()
        } else {
            self.current.clone() + rest
        }
    }

    /// Accepts a suggestion. Returns the text to type to complete it,
    /// including the trailing space.
    pub fn accept(&mut self, suggestion: &str) -> String {
        let rest = match suggestion.strip_prefix(&self.current) {
            Some(rest) => rest.to_owned(),
            // Not one of ours: skip as many characters as were typed.
            None => suggestion
                .chars()
                .skip(self.current.chars().count())
                .collect(),
        };
        self.current = suggestion.to_owned();
        self.finish_word();
        rest + " "
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\''
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(s: &mut Suggester, text: &str) {
        for c in text.chars() {
            s.apply(match c {
                ' ' => TextEffect::WordBreak,
                '\u{8}' => TextEffect::Backspace,
                c => TextEffect::Char(c),
            });
        }
    }

    #[test]
    fn suggests_common_words_for_a_prefix() {
        let mut s = Suggester::new();
        typed(&mut s, "th");
        assert_eq!(s.suggestions(3), vec!["the", "that", "they"]);
    }

    #[test]
    fn nothing_without_a_prefix() {
        let s = Suggester::new();
        assert!(s.suggestions(3).is_empty());
    }

    #[test]
    fn a_zero_limit_gives_nothing() {
        let mut s = Suggester::new();
        typed(&mut s, "t");
        assert!(s.suggestions(0).is_empty());
    }

    #[test]
    fn follows_the_typed_case() {
        let mut s = Suggester::new();
        typed(&mut s, "Wh");
        assert_eq!(s.suggestions(1), vec!["What"]);
        let mut s = Suggester::new();
        typed(&mut s, "WH");
        assert_eq!(s.suggestions(1), vec!["WHAT"]);
    }

    #[test]
    fn suggestions_start_with_exactly_what_was_typed() {
        let mut s = Suggester::new();
        typed(&mut s, "T");
        assert_eq!(s.suggestions(1), vec!["The"]);
        // Odd casing is kept rather than "corrected" on screen only.
        let mut s = Suggester::new();
        typed(&mut s, "tH");
        assert_eq!(s.suggestions(1), vec!["tHe"]);
        assert_eq!(s.accept("tHe"), "e ");
    }

    #[test]
    fn case_changes_that_change_length_complete_correctly() {
        let mut s = Suggester::new();
        // "İ" lowercases to two chars, i + combining dot, so the typed
        // prefix is shorter than its lowercase form.
        typed(&mut s, "İstanbul ");
        typed(&mut s, "İs");
        assert_eq!(s.suggestions(1), vec!["İstanbul"]);
        assert_eq!(s.accept("İstanbul"), "tanbul ");
    }

    #[test]
    fn backspace_and_breaks_edit_the_current_word() {
        let mut s = Suggester::new();
        typed(&mut s, "hex\u{8}");
        assert_eq!(s.current(), "he");
        typed(&mut s, " ");
        assert_eq!(s.current(), "");
        typed(&mut s, "ab");
        s.apply(TextEffect::Reset);
        assert_eq!(s.current(), "");
        typed(&mut s, "a.");
        assert_eq!(s.current(), "");
    }

    #[test]
    fn quotes_around_words_are_not_part_of_them() {
        let mut s = Suggester::new();
        typed(&mut s, "'hel");
        assert_eq!(s.current(), "hel");
        typed(&mut s, "lo' world' don't ");
        typed(&mut s, "hel");
        assert_eq!(s.suggestions(1), vec!["hello"]);
        assert!(s.learned.contains_key("world"));
        assert!(s.learned.contains_key("don't"));
        assert!(!s.learned.keys().any(|w| w.ends_with('\'')));
    }

    #[test]
    fn learned_words_come_first() {
        let mut s = Suggester::new();
        typed(&mut s, "thermostat thermostat th");
        assert_eq!(s.suggestions(2), vec!["thermostat", "the"]);
    }

    #[test]
    fn accepting_types_the_rest_and_a_space() {
        let mut s = Suggester::new();
        typed(&mut s, "Hel");
        assert_eq!(s.accept("Hello"), "lo ");
        assert_eq!(s.current(), "");
        typed(&mut s, "hel");
        assert_eq!(s.suggestions(1), vec!["hello"]);
    }

    #[test]
    fn the_word_list_is_clean() {
        let s = Suggester::new();
        assert!(s.dictionary.len() > 1000);
        // One-letter words are never suggested: they are already typed.
        assert!(s.dictionary.iter().all(|w| w.chars().count() >= 2));
        // Lookups compare against the lowercased typed text.
        assert!(
            s.dictionary
                .iter()
                .all(|w| !w.chars().any(char::is_uppercase))
        );
        // Duplicates would only be filtered out at startup.
        assert_eq!(s.dictionary.len(), WORDS.split_whitespace().count());
    }
}
