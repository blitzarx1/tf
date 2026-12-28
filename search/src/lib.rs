//! How a text finds a task: the one rule of `tf list --search` and of the search boxes of the live
//! page, so that both find the same tasks. Pure: the same input gives the same answer.

/// The words of `text`, each with the place of its first letter, sentence by sentence. A sentence
/// ends with `.`, `!` or `?` before a space, at a blank line and before an item of a list; a word is what stands
/// between spaces, without the punctuation at its ends (`tf.md` and `dynamic-plan-mode` are words).
fn sentences(text: &str) -> Vec<Vec<(usize, Vec<char>)>> {
    let mut out = vec![Vec::new()];
    // the place of the first letter of the line in the text
    let mut start = 0;
    for line in text.split('\n') {
        let item = line.trim_start().split(' ').next().unwrap_or("");
        let number = item.strip_suffix('.').unwrap_or("");
        let number = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
        if number || ["", "*", "-"].contains(&item) {
            out.push(Vec::new());
        }
        let chars: Vec<char> = line.chars().collect();
        let mut at = 0;
        for word in chars.split(|c| c.is_whitespace()) {
            let first = word.iter().position(|c| c.is_alphanumeric());
            let last = word.iter().rposition(|c| c.is_alphanumeric());
            if let (Some(first), Some(last)) = (first, last) {
                let sentence = out.last_mut().expect("there is always one");
                sentence.push((start + at + first, word[first..=last].to_vec()));
                let mut rest = word[last..].iter();
                if rest.any(|c| ['.', '!', '?'].contains(c)) {
                    out.push(Vec::new());
                }
            }
            at += word.len() + 1;
        }
        start += chars.len() + 1;
    }
    out
}

/// The least number of letters of `word` that are skipped or stand before the match of `query`: its
/// letters in order, not next to each other. None when it does not match.
fn within(query: &[char], word: &[char]) -> Option<usize> {
    let starts = (0..word.len()).filter(|&i| word[i] == query[0]);
    let cost = starts.filter_map(|i| {
        let (mut at, mut cost) = (i, i);
        for c in &query[1..] {
            let next = word[at + 1..].iter().position(|t| t == c)?;
            cost += next;
            at += next + 1;
        }
        Some(cost)
    });
    cost.min()
}

/// The fuzzy match of `query` in `text`, the score of the best one or None. The query is split on
/// whitespace. Every word of it must match inside one word of the text (a subsequence: its letters
/// stand there in order, not next to each other; case is ignored), and all of them in one sentence.
/// The cost of a word is the place of the word it matches plus the letters it skips; so a prefix or
/// an exact piece costs least. The scores of the words add up, lower is better; an empty query
/// matches every text with 0.
pub fn fuzzy(query: &str, text: &str) -> Option<u32> {
    // the punctuation at the ends of a word is no part of the words of a text
    let typed = query.to_lowercase();
    let query: Vec<Vec<char>> = typed
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(|w| w.chars().collect())
        .collect();
    // nothing but punctuation is in no word
    if query.is_empty() && !typed.trim().is_empty() {
        return None;
    }
    let of = |sentence: &Vec<(usize, Vec<char>)>| {
        query.iter().try_fold(0, |sum, q| {
            let words = sentence.iter();
            let best = words.filter_map(|(at, w)| Some(at + within(q, w)?)).min()?;
            Some(sum + best as u32)
        })
    };
    sentences(&text.to_lowercase()).iter().filter_map(of).min()
}

/// How a text matches a task; the closest is the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Match {
    /// Its title, with the score of `fuzzy`.
    Title(u32),
    /// Its description, with the score of `fuzzy`.
    Text(u32),
    /// Its name (the id): a piece of it, as typed.
    Name,
}

/// How `query` matches the task of this name (its id), title and description: fuzzy in the title and
/// in the description, as typed in the name. The notes are not searched.
pub fn task(query: &str, name: &str, title: &str, body: &str) -> Option<Match> {
    let title = fuzzy(query, title).map(Match::Title);
    let text = || fuzzy(query, body).map(Match::Text);
    let named = || name.contains(query.trim()).then_some(Match::Name);
    title.or_else(text).or_else(named)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_a_subsequence_of_one_word_and_the_closest_scores_least() {
        let f = fuzzy;
        assert_eq!(f("", "anything"), Some(0));
        assert_eq!(f("   ", "anything"), Some(0));
        assert_eq!(f("...", "any... thing"), None);
        assert_eq!(f("session", "session search"), Some(0));
        assert!(f("srch", "session search").is_some());
        assert!(f("SRCH", "Session Search").is_some());
        // the letters may not spread over several words
        assert_eq!(f("ssrch", "session search"), None);
        assert_eq!(f("log", "all of the graph"), None);
        // the order of the letters matters
        assert_eq!(f("hcraes", "session search"), None);
        // every word must match, in any order
        assert!(f("srch sess", "session search").is_some());
        assert_eq!(f("sess zzz", "session search"), None);
        // a tag, a path and a file name are one word
        assert!(f("dpm", "dynamic-plan-mode").is_some());
        assert_eq!(f("tf.md", "in `tf.md`, always"), Some(4));
        assert!(f("dev/tf", "/dev/tf").is_some());
        // a prefix is closer than a scattered match, which is closer than a later one
        assert!(f("se", "search") < f("se", "a search"));
        assert!(f("sh", "search") > f("se", "search"));
    }

    #[test]
    fn all_the_words_stand_in_one_sentence() {
        let text =
            "The log is long.\nIt has\nno end! See `tf.md` here\n\nnew part\n* one item\n2. two";
        for yes in [
            "log long",
            "has end",
            "see tf.md here",
            "new part",
            "one item",
        ] {
            assert!(fuzzy(yes, text).is_some(), "{yes}");
        }
        for no in ["log end", "end see", "here new", "part item", "item two"] {
            assert_eq!(fuzzy(no, text), None, "{no}");
        }
    }

    #[test]
    fn a_task_is_found_by_its_title_then_its_description_then_a_piece_of_its_id() {
        let find = |q| task(q, "1790", "second", "Has a Hidden word. And more.");
        assert_eq!(find("second"), Some(Match::Title(0)));
        assert!(matches!(find("scnd"), Some(Match::Title(n)) if n > 0));
        assert!(matches!(find(" hidden WO "), Some(Match::Text(_))));
        assert!(matches!(find("hddn"), Some(Match::Text(_))));
        assert_eq!(find("word more"), None);
        assert_eq!(find("179"), Some(Match::Name));
        assert!(Match::Title(90) < Match::Text(0) && Match::Text(90) < Match::Name);
    }
}
