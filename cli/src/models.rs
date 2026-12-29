//! The models the owner may pick for an agent of the live: one list, which the page and the prompt of
//! the recommendation get from here. The first one is the default of the planning and of the
//! implementation. A model that is not in the list is refused, never passed on.

use crate::price;
use serde_json::{json, Value};

pub struct Model {
    /// The id Claude Code takes (`--model`).
    pub id: &'static str,
    pub name: &'static str,
    /// What it is good for, in a few words.
    pub good: &'static str,
}

pub const ALL: [Model; 4] = [
    Model {
        id: "claude-opus-5-6",
        name: "Opus 5.6",
        good: "most tasks, also large ones with many files",
    },
    Model {
        id: "claude-fable-5-2",
        name: "Fable 5.2",
        good: "the hardest work: an unclear cause, a design over many parts",
    },
    Model {
        id: "claude-sonnet-5-6",
        name: "Sonnet 5.6",
        good: "clear work in a few files",
    },
    Model {
        id: "claude-haiku-5-5",
        name: "Haiku 5.5",
        good: "small changes that are described exactly",
    },
];

pub const DEFAULT: &Model = &ALL[0];

/// The model `text` names, by its id or by the short name of `price::name`; none for any other text.
pub fn find(text: &str) -> Option<&'static Model> {
    let text = price::name(text.trim());
    ALL.iter().find(|m| price::name(m.id) == text)
}

/// The name of the model `text` for a reader: a model that is not in the list keeps its short name.
pub fn called(text: &str) -> String {
    find(text).map_or(price::name(text).to_string(), |m| m.name.into())
}

/// The model of a request: the default when it names none, an error when it is not in the list.
pub fn asked(text: &str) -> Result<&'static Model, String> {
    match text.trim() {
        "" => Ok(DEFAULT),
        t => find(t).ok_or(format!("no such model: {t}")),
    }
}

impl Model {
    /// `$4 in, $20 out`: the prices of a million tokens.
    pub fn price(&self) -> String {
        let dollars = |n: u64| match n % 1000 {
            0 => format!("${}", n / 1000),
            _ => format!("${:.2}", n as f64 / 1000.0),
        };
        let of = price::per_million(price::name(self.id));
        of.map_or(String::new(), |(input, output)| {
            format!("{} in, {} out", dollars(input), dollars(output))
        })
    }
}

/// The list for a prompt.
pub fn text() -> String {
    let one = |m: &Model| {
        let price = m.price();
        format!(
            "* {} ({}): {}; {price} for a million tokens\n",
            m.id, m.name, m.good
        )
    };
    format!("# The models\n{}", ALL.iter().map(one).collect::<String>())
}

/// The list for the page.
pub fn json() -> Value {
    let one =
        |m: &Model| json!({"model": m.id, "name": m.name, "good": m.good, "price": m.price()});
    ALL.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_found_by_its_names_and_every_one_has_a_price() {
        assert_eq!(asked("").unwrap().id, "claude-opus-5-6");
        for name in ["claude-sonnet-5-6", "sonnet-5-6", " sonnet-5-6 "] {
            assert_eq!(find(name).unwrap().name, "Sonnet 5.6");
        }
        for bad in ["sonnet", "opus-9", "claude-opus-5-6; rm x", "--tools"] {
            assert!(find(bad).is_none() && asked(bad).is_err(), "{bad}");
        }
        assert!(ALL.iter().all(|m| !m.price().is_empty()));
        assert_eq!(DEFAULT.price(), "$4 in, $20 out");
        assert_eq!(ALL[3].price(), "$0.10 in, $0.50 out");
    }
}
