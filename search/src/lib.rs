//! How a text finds a task: the one rule of `tf list --search` and of the search boxes of the live
//! page, so that both find the same tasks. Pure: the same input gives the same answer.

/// The fuzzy match of `query` in `text`, the score of the best one or None. The query is split on
/// whitespace and every word must match (a subsequence: its letters stand in the text in order,
/// not next to each other; case is ignored). The cost of a word is, for the best place it can start
/// at, the offset of that place plus the letters of the text it skips; so a prefix or an exact
/// piece costs least. The scores of the words add up, lower is better; an empty query matches
/// every text with 0.
pub fn fuzzy(query: &str, text: &str) -> Option<u32> {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let mut total = 0;
    for word in query.to_lowercase().split_whitespace() {
        let w: Vec<char> = word.chars().collect();
        let best = (0..text.len())
            .filter(|&i| text[i] == w[0])
            .filter_map(|i| {
                let (mut at, mut cost) = (i, i);
                for c in &w[1..] {
                    let next = text[at + 1..].iter().position(|t| t == c)?;
                    cost += next;
                    at += next + 1;
                }
                Some(cost as u32)
            })
            .min()?;
        total += best;
    }
    Some(total)
}

/// How a text matches a task; the closest is the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Match {
    /// Its title, with the score of `fuzzy`.
    Title(u32),
    /// Its description or its name (the id): there the text stands as it is typed.
    Text,
}

/// How `query` matches the task of this name (its id), title and description: fuzzy in the title,
/// as typed (case and the spaces around ignored) in the other two. The notes are not searched.
pub fn task(query: &str, name: &str, title: &str, body: &str) -> Option<Match> {
    let q = query.trim().to_lowercase();
    match fuzzy(&q, title) {
        Some(score) => Some(Match::Title(score)),
        None => (body.to_lowercase().contains(&q) || name.contains(&q)).then_some(Match::Text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_is_a_subsequence_of_every_word_and_the_closest_scores_least() {
        let f = fuzzy;
        assert_eq!(f("", "anything"), Some(0));
        assert_eq!(f("   ", "anything"), Some(0));
        assert_eq!(f("session", "session search"), Some(0));
        assert!(f("ssrch", "session search").is_some());
        assert!(f("SSRCH", "Session Search").is_some());
        // the order of the letters matters
        assert_eq!(f("hcraes", "session search"), None);
        assert_eq!(f("zz", "session search"), None);
        // every word must match
        assert!(f("sess srch", "session search").is_some());
        assert_eq!(f("sess zzz", "session search"), None);
        // a prefix is closer than a scattered match, which is closer than a later one
        assert!(f("se", "search") < f("se", "a search"));
        assert!(f("sh", "search") > f("se", "search"));
        // the same input, the same score
        assert_eq!(f("ssrch", "session search"), f("ssrch", "session search"));
    }

    #[test]
    fn a_task_is_found_by_the_letters_of_its_title_and_by_pieces_of_the_rest() {
        let find = |q| task(q, "1790", "second", "Has a Hidden word.");
        assert_eq!(find("second"), Some(Match::Title(0)));
        assert!(matches!(find("scnd"), Some(Match::Title(n)) if n > 0));
        assert_eq!(find(" hidden WO "), Some(Match::Text));
        assert_eq!(find("hdnwd"), None);
        assert_eq!(find("179"), Some(Match::Text));
        assert!(Match::Title(90) < Match::Text);
    }
}
