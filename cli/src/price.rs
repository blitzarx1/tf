//! What an answer of a model costs: its tokens at the public prices of the Claude API. The prices are
//! the table below, read on 2026-12-28 from https://platform.claude.com/docs/en/about-claude/pricing; a
//! model that is not there has no price, which is said and never guessed. On a subscription it is what
//! the tokens would cost, not a bill.
//!
//! The costs are whole nano-dollars, so the same answers always give the same sum.

use serde_json::Value;

/// The prices of a model in thousandths of a dollar for a million tokens, which is nano-dollars for one.
struct Price {
    input: u64,
    /// A write to the cache of five minutes, and to the one of an hour.
    write: u64,
    write_hour: u64,
    read: u64,
    output: u64,
}

const fn price(input: u64, write: u64, write_hour: u64, read: u64, output: u64) -> Price {
    Price {
        input,
        write,
        write_hour,
        read,
        output,
    }
}

/// A request of Haiku 5.5 with more input than this pays the higher prices.
const LONG_PROMPT: u64 = 100_000;
/// A search of the web, in nano-dollars.
const SEARCH: u64 = 10_000_000;

/// The price of the model with the short name `name` for a request with `prompt` tokens of input.
fn of(name: &str, prompt: u64) -> Option<Price> {
    Some(match name {
        "fable-5-2" | "mythos-5-2" => price(8_000, 10_000, 16_000, 200, 40_000),
        "fable-5-1" | "mythos-5-1" => price(10_000, 12_500, 20_000, 250, 50_000),
        "fable-5" | "mythos-5" => price(10_000, 12_500, 20_000, 1_000, 50_000),
        "opus-5-6" | "opus-5-5" => price(4_000, 5_000, 8_000, 200, 20_000),
        "opus-5" | "opus-4-8" | "opus-4-7" | "opus-4-6" | "opus-4-5" => {
            price(5_000, 6_250, 10_000, 500, 25_000)
        }
        "sonnet-5-6" | "sonnet-5-5" => price(2_000, 2_500, 4_000, 100, 10_000),
        "sonnet-5" => price(2_000, 2_500, 4_000, 200, 10_000),
        "sonnet-4-6" | "sonnet-4-5" => price(3_000, 3_750, 6_000, 300, 15_000),
        "haiku-5-5" if prompt > LONG_PROMPT => price(500, 625, 1_000, 50, 2_500),
        "haiku-5-5" => price(100, 125, 200, 10, 500),
        "haiku-4-5" => price(1_000, 1_250, 2_000, 100, 5_000),
        _ => return None,
    })
}

/// What a million tokens cost, in thousandths of a dollar: the input and the output of a short request.
pub fn per_million(name: &str) -> Option<(u64, u64)> {
    of(name, 0).map(|p| (p.input, p.output))
}

/// The models that have a fast mode, at twice the price.
const FAST: [&str; 5] = ["fable-5-2", "mythos-5-2", "opus-5-6", "opus-5-5", "opus-5"];

/// The short name of a model: its id with no `claude-`, no date and no mark in brackets at its end.
pub fn name(model: &str) -> &str {
    let id = model.strip_prefix("claude-").unwrap_or(model);
    let id = id.split_once('[').map_or(id, |(id, _)| id);
    match id.rsplit_once('-') {
        Some((id, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => id,
        _ => id,
    }
}

/// What the answer `message` of a transcript costs, in nano-dollars. None when its model has no known
/// price; an answer with no tokens costs nothing, whoever wrote it.
pub fn cost(message: &Value) -> Option<u64> {
    let u = &message["usage"];
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let (input, output) = (n(&u["input_tokens"]), n(&u["output_tokens"]));
    let (write, read) = (
        n(&u["cache_creation_input_tokens"]),
        n(&u["cache_read_input_tokens"]),
    );
    let prompt = input + write + read;
    if prompt + output == 0 {
        return Some(0);
    }
    let name = name(message["model"].as_str()?);
    let p = of(name, prompt)?;
    let hour = n(&u["cache_creation"]["ephemeral_1h_input_tokens"]).min(write);
    let mut sum = input * p.input
        + (write - hour) * p.write
        + hour * p.write_hour
        + read * p.read
        + output * p.output;
    if u["speed"] == "fast" && FAST.contains(&name) {
        sum *= 2;
    }
    if u["inference_geo"] == "us" {
        sum = sum * 11 / 10;
    }
    Some(sum + n(&u["server_tool_use"]["web_search_requests"]) * SEARCH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of_usage(model: &str, usage: Value) -> Option<u64> {
        cost(&json!({"model": model, "usage": usage}))
    }

    #[test]
    fn every_kind_of_token_has_its_price() {
        let usage = json!({"input_tokens": 1, "output_tokens": 10, "cache_read_input_tokens": 1000,
            "cache_creation_input_tokens": 300,
            "cache_creation": {"ephemeral_5m_input_tokens": 100, "ephemeral_1h_input_tokens": 200}});
        let plain = 4_000 + 200_000 + 200_000 + 500_000 + 1_600_000;
        assert_eq!(of_usage("claude-opus-5-6", usage.clone()), Some(plain));
        let with = |key: &str, v: Value| {
            let mut u = usage.clone();
            u[key] = v;
            u
        };
        let cost = |u: Value| of_usage("claude-opus-5-6", u);
        assert_eq!(cost(with("speed", "fast".into())), Some(2 * plain));
        assert_eq!(cost(with("speed", "standard".into())), Some(plain));
        assert_eq!(
            cost(with("inference_geo", "us".into())),
            Some(plain * 11 / 10)
        );
        let search = json!({"web_search_requests": 2});
        assert_eq!(
            cost(with("server_tool_use", search)),
            Some(plain + 20_000_000)
        );
        // a write with no split is one of five minutes
        assert_eq!(
            cost(json!({"cache_creation_input_tokens": 300})),
            Some(1_500_000)
        );
    }

    #[test]
    fn a_long_prompt_of_haiku_pays_more() {
        let usage = |read: u64| json!({"cache_read_input_tokens": read, "output_tokens": 1});
        let cost = |read| of_usage("claude-haiku-5-5", usage(read));
        assert_eq!(cost(100_000), Some(1_000_500));
        assert_eq!(cost(100_001), Some(100_001 * 50 + 2_500));
    }

    #[test]
    fn a_model_is_known_by_its_short_name_or_has_no_price() {
        for (id, short) in [
            ("claude-opus-5-6", "opus-5-6"),
            ("claude-haiku-4-5-20251001", "haiku-4-5"),
            ("claude-sonnet-5-6[1m]", "sonnet-5-6"),
            ("<synthetic>", "<synthetic>"),
        ] {
            assert_eq!(name(id), short);
        }
        let one = || json!({"output_tokens": 1});
        assert_eq!(of_usage("claude-haiku-4-5-20251001", one()), Some(5_000));
        assert_eq!(of_usage("claude-opus-9", one()), None);
        assert_eq!(cost(&json!({"usage": one()})), None);
        assert_eq!(
            of_usage("<synthetic>", json!({"output_tokens": 0})),
            Some(0)
        );
    }
}
