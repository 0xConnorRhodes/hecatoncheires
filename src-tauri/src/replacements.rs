//! Deterministic word replacements.
//!
//! Semantics match the reference implementations this feature was
//! ported from: a rule is one correct term plus a list of variants;
//! each variant is matched as a whole word, case-insensitively, with
//! the variant text escaped so it is matched literally; the
//! replacement is the correct term verbatim. Replacements run on the
//! raw transcript first, before any language-model post-processing.

use crate::declared_config::ReplacementRule;
use regex::Regex;
use std::sync::OnceLock;

/// Apply every rule to `text`, in declaration order, variant by
/// variant within each rule (the reference behavior).
pub fn apply_word_replacements(text: &str, rules: &[ReplacementRule]) -> String {
    if rules.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let mut out = text.to_string();
    for rule in rules {
        for variant in &rule.variants {
            if variant.is_empty() {
                continue;
            }
            if let Some(re) = variant_regex(variant) {
                out = re.replace_all(&out, |_: &regex::Captures| rule.correct.as_str()).into_owned();
            }
        }
    }
    out
}

fn variant_regex(variant: &str) -> Option<Regex> {
    // A small cache is not worth the bookkeeping here; rule lists are
    // short and transcripts are processed once. The pattern mirrors
    // the reference: \b<escaped variant>\b with case folding.
    static CACHE: OnceLock<std::sync::Mutex<Vec<(String, Regex)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    if let Ok(guard) = cache.lock() {
        if let Some((_, re)) = guard.iter().find(|(v, _)| v == variant) {
            return Some(re.clone());
        }
    }
    let pattern = format!(r"\b{}\b", regex::escape(variant));
    let re = Regex::new(&format!("(?i){pattern}")).ok()?;
    if let Ok(mut guard) = cache.lock() {
        guard.push((variant.to_string(), re.clone()));
    }
    Some(re)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(correct: &str, variants: &[&str]) -> ReplacementRule {
        ReplacementRule {
            correct: correct.to_string(),
            variants: variants.iter().map(|v| v.to_string()).collect(),
        }
    }

    #[test]
    fn whole_word_only() {
        let rules = [rule("opp", &["op"])];
        // "op" inside another word is not a whole word.
        assert_eq!(apply_word_replacements("the operation", &rules), "the operation");
        assert_eq!(apply_word_replacements("op the op", &rules), "opp the opp");
    }

    #[test]
    fn case_insensitive() {
        let rules = [rule("Verkada", &["ricotta"])];
        assert_eq!(apply_word_replacements("Ricotta", &rules), "Verkada");
        assert_eq!(apply_word_replacements("RICOTTA", &rules), "Verkada");
        assert_eq!(apply_word_replacements("ricotta", &rules), "Verkada");
    }

    #[test]
    fn overlapping_variants() {
        // One rule's variant is a prefix of another's: whole-word
        // matching keeps them independent.
        let rules = [rule("TX-Ramp", &["TexRamp", "TextRamp"])];
        assert_eq!(
            apply_word_replacements("TexRamp and TextRamp", &rules),
            "TX-Ramp and TX-Ramp"
        );
        // Two rules where the first replacement feeds the second is
        // applied in declaration order, like the reference.
        let rules = [rule("want to", &["wanna"]), rule("TUI", &["2E"])];
        assert_eq!(apply_word_replacements("wanna 2E", &rules), "want to TUI");
    }

    #[test]
    fn punctuation_adjacency() {
        let rules = [rule("Verkada", &["verkata"])];
        assert_eq!(
            apply_word_replacements("ask verkata, then (verkata).", &rules),
            "ask Verkada, then (Verkada)."
        );
    }

    #[test]
    fn variant_text_is_literal() {
        // Regex metacharacters in a variant match literally.
        let rules = [rule("C++", &["c plus plus"])];
        assert_eq!(apply_word_replacements("c plus plus", &rules), "C++");
        let rules = [rule("eshell", &["Eshelle"])];
        assert_eq!(apply_word_replacements("Eshelle!", &rules), "eshell!");
    }

    #[test]
    fn no_rules_is_noop() {
        assert_eq!(apply_word_replacements("anything at all", &[]), "anything at all");
        let rules = [rule("Verkada", &["verkata"])];
        assert_eq!(apply_word_replacements("", &rules), "");
    }
}
