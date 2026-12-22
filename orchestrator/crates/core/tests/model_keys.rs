//! A person's own model key (a decision of the platform): the pure rules. A key has a shape, a provider
//! has a name, an own model has an id of its own, a daily cap is a positive count, and a call on the person's
//! own key costs no money.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;

fn month() -> UsageMonth {
    "2026-10".parse().unwrap()
}

fn line(provider: Option<&str>, model: &str, input: u64, output: u64) -> ModelTokens {
    ModelTokens {
        provider: provider.map(Into::into),
        model: model.into(),
        tokens: TokenCounts {
            input_tokens: input,
            output_tokens: output,
            total_tokens: input + output,
            ..TokenCounts::default()
        },
    }
}

fn totals(models: Vec<ModelTokens>) -> UsageMonthTotals {
    UsageMonthTotals::new(month(), 1, models, Vec::new(), Vec::new())
}

#[test]
fn a_key_is_8_to_512_printable_ascii_characters_with_no_space() {
    assert!(check_key_shape("sk-abcdefgh").is_ok());
    assert!(check_key_shape(&"k".repeat(512)).is_ok());
    for bad in [
        "short",
        "has space in it",
        "tab\there-key",
        "caf\u{e9}-key-123",
        "line\nbreak-key",
        "",
    ] {
        assert_eq!(check_key_shape(bad), Err(KeyShapeError), "{bad:?}");
    }
    assert_eq!(check_key_shape(&"k".repeat(513)), Err(KeyShapeError));
}

#[test]
fn a_key_shape_error_never_holds_the_key() {
    let err = check_key_shape("bad key with secret-material").unwrap_err();
    assert!(!format!("{err} {err:?}").contains("secret-material"));
}

#[test]
fn a_provider_is_a_lower_case_name() {
    assert!(ProviderId::parse("openai").is_ok());
    assert!(ProviderId::parse("together-ai2").is_ok());
    for bad in ["", "OpenAI", "open ai", "a/b", "-x", "x-", &"p".repeat(33)] {
        assert!(ProviderId::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn an_own_model_name_carries_its_provider_and_is_a_chat_model_id() {
    let openai = ProviderId::parse("openai").unwrap();
    assert_eq!(own_model_provider("own.openai.gpt-4.1"), Some("openai"));
    assert_eq!(
        own_model_provider("own.openrouter.x-1a2b3c4d"),
        Some("openrouter")
    );
    for not in [
        "gpt-5",
        "own.",
        "own.openai",
        "own.openai.",
        "own..x",
        "Own.openai.x",
        "own/openai/gpt-5",
        "org-acme/x",
    ] {
        assert_eq!(own_model_provider(not), None, "{not:?}");
    }
    assert!(is_own_model("own.openai.gpt-4.1"));
    assert!(!is_own_model("own/openai/gpt-4.1"));
    assert!(!is_own_model("org-acme/gpt-5"));
    // a name the gateway minted is kept as it is, with the provider's exact id and the label beside it
    let kept = OwnModel::new(&openai, "own.openai.gpt-4.1", "gpt-4.1", "GPT 4.1").unwrap();
    assert_eq!(kept.name(), "own.openai.gpt-4.1");
    assert_eq!(kept.provider_model(), "gpt-4.1");
    assert_eq!(kept.label(), "GPT 4.1");
    // the exact provider id may hold any character: it is never read back out of the name
    let odd = OwnModel::new(
        &openai,
        "own.openai.accounts-x-1a2b3c4d",
        "accounts/x:v1",
        "X",
    )
    .unwrap();
    assert_eq!(odd.provider_model(), "accounts/x:v1");
    // a blank label falls back to the provider's id
    assert_eq!(
        OwnModel::new(&openai, "own.openai.a", "a/b", " ")
            .unwrap()
            .label(),
        "a/b"
    );
    // a name that is not a chat model id, or not under its own provider, is not kept
    let long = format!("own.openai.{}", "a".repeat(60));
    for bad in [
        "own.openai.GPT",
        "own.openai.a/b",
        "own.openai.a:b",
        "own.openai.",
        "own.anthropic.claude",
        "gpt-4.1",
        "own/openai/gpt-4.1",
        long.as_str(),
    ] {
        assert!(OwnModel::new(&openai, bad, "x", "x").is_none(), "{bad:?}");
    }
    assert!(OwnModel::new(&openai, "own.openai.ok", "", "x").is_none());
    assert!(OwnModel::new(&openai, "own.openai.ok", "x\u{7}y", "x").is_none());
    assert!(OwnModel::new(&openai, "own.openai.ok", "x\n", "x").is_none());
}

#[test]
fn a_label_is_counted_in_characters_and_never_costs_a_model() {
    let p = ProviderId::parse("openai").unwrap();
    let name = "own.openai.m";
    // 60 Chinese characters are 180 bytes, and the contract allows 80 characters
    let zh = "模".repeat(60);
    assert_eq!(OwnModel::new(&p, name, "m", &zh).unwrap().label(), zh);
    // a longer label is cut to 80 characters and the model stays
    let cut = OwnModel::new(&p, name, "m", &"é".repeat(100)).unwrap();
    assert_eq!(cut.label().chars().count(), MAX_MODEL_LABEL_CHARS);
    // a control character leaves the label; the model stays
    assert_eq!(
        OwnModel::new(&p, name, "m", "Mo\u{0}del\n 1")
            .unwrap()
            .label(),
        "Model 1"
    );
    // a label of nothing but spaces and controls is the provider's id
    assert_eq!(
        OwnModel::new(&p, name, "gpt/x", " \u{1}\t ")
            .unwrap()
            .label(),
        "gpt/x"
    );
}

#[test]
fn the_provider_id_may_be_256_bytes_and_no_more() {
    let p = ProviderId::parse("openai").unwrap();
    assert!(OwnModel::new(&p, "own.openai.m", &"x".repeat(256), "m").is_some());
    assert!(OwnModel::new(&p, "own.openai.m", &"x".repeat(257), "m").is_none());
    // the label of a long id is cut with it
    let kept = OwnModel::new(&p, "own.openai.m", &"y".repeat(256), "").unwrap();
    assert_eq!(kept.label().chars().count(), MAX_MODEL_LABEL_CHARS);
    assert_eq!(kept.provider_model().len(), 256);
}

#[test]
fn the_contracts_examples_are_kept_as_they_are() {
    let fireworks = ProviderId::parse("fireworks").unwrap();
    let id = "accounts/fireworks/models/llama-v3p1-70b-instruct";
    let name = "own.fireworks.accounts-fireworks-models-llama-v3p1-70b--d64d1665";
    assert_eq!(name.len(), 64);
    let m = OwnModel::new(&fireworks, name, id, "Llama 3.1 70B Instruct").unwrap();
    assert_eq!((m.name(), m.provider_model()), (name, id));
    let router = ProviderId::parse("openrouter").unwrap();
    let id = "meta-llama/llama-3.3-70b-instruct:free";
    let name = "own.openrouter.meta-llama-llama-3.3-70b-instruct-free-bf4eef56";
    assert_eq!(name.len(), 62);
    let m = OwnModel::new(&router, name, id, id).unwrap();
    assert_eq!((m.name(), m.provider_model()), (name, id));
    // the gateway's own example of a name that fits as it is
    assert!(
        OwnModel::new(
            &ProviderId::parse("openai").unwrap(),
            "own.openai.gpt-4.1",
            "gpt-4.1",
            "gpt-4.1"
        )
        .is_some()
    );
}

#[test]
fn a_daily_cap_is_a_positive_count_of_tokens() {
    assert_eq!(check_daily_cap(None), Ok(None));
    assert_eq!(check_daily_cap(Some(1)), Ok(Some(1)));
    assert_eq!(
        check_daily_cap(Some(MAX_DAILY_CAP_TOKENS)),
        Ok(Some(MAX_DAILY_CAP_TOKENS))
    );
    assert_eq!(check_daily_cap(Some(0)), Err(CapError));
    assert_eq!(
        check_daily_cap(Some(MAX_DAILY_CAP_TOKENS + 1)),
        Err(CapError)
    );
}

#[test]
fn a_state_has_a_wire_spelling_that_reads_back() {
    for state in [ModelKeyState::Ready, ModelKeyState::Refused] {
        assert_eq!(ModelKeyState::parse(state.as_str()), Some(state));
    }
    assert_eq!(ModelKeyState::parse("checking"), None);
}

fn served(pairs: &[(&str, u64)]) -> std::collections::BTreeMap<String, u64> {
    pairs.iter().map(|(m, n)| ((*m).to_owned(), *n)).collect()
}

fn priced_table() -> PriceTable {
    PriceTable::new(
        Currency::new("EUR").unwrap(),
        vec![ModelPrice {
            provider: Some("openai".into()),
            model: "own.openai.gpt-5".into(),
            input: Micros::new(1_000_000),
            cached_input: Micros::new(1_000_000),
            output: Micros::new(2_000_000),
        }],
        None,
    )
    .unwrap()
}

#[test]
fn a_line_labelled_own_by_the_agent_alone_is_charged_like_any_other() {
    // the model string comes from the agent's own usage events, which may lie: with no fact from the gateway
    // the line is a platform line, unpriced here for want of a price, and counted in the allowance
    let t = totals(vec![line(Some("openai"), "own.openai.gpt-5", 1_000, 500)]);
    let priced = price_month(None, &t);
    assert!(
        matches!(priced.models[0].price, LinePrice::Unpriced(_)),
        "{:?}",
        priced.models[0].price
    );
    assert!(!priced.total.complete);
    assert_eq!(platform_tokens(&t, &served(&[])), 1_500);
}

#[test]
fn a_line_the_gateway_served_in_full_on_the_persons_key_costs_nothing_and_is_not_unpriced() {
    let t = totals(vec![line(Some("openai"), "own.openai.gpt-5", 1_000, 500)]);
    let s = served(&[("own.openai.gpt-5", 1_500)]);
    let priced = price_month_served(None, &t, &s);
    assert_eq!(priced.models[0].price, LinePrice::Priced(Micros::ZERO));
    assert!(priced.total.complete);
    assert_eq!(platform_tokens(&t, &s), 0);
}

#[test]
fn one_real_call_does_not_make_a_million_labelled_tokens_free() {
    // the gateway served 100 tokens; the agent reports a million on the same model
    let t = totals(vec![line(
        Some("openai"),
        "own.openai.gpt-5",
        600_000,
        400_000,
    )]);
    let s = served(&[("own.openai.gpt-5", 100)]);
    assert_eq!(platform_tokens(&t, &s), 999_900);
    let table = priced_table();
    let all = price_month_served(Some(&table), &t, &served(&[]));
    let part = price_month_served(Some(&table), &t, &s);
    let (all, part) = (
        all.models[0].price.amount().unwrap().get(),
        part.models[0].price.amount().unwrap().get(),
    );
    assert!(part > 0 && part < all, "{part} vs {all}");
    // the platform never undercharges: the part is at least the cost of the tokens above what was served
    assert!(part >= all * 999_900 / 1_000_000 - 2, "{part} vs {all}");
    // the platform part keeps the shape of the counts
    let rest = platform_part(&t.models[0].tokens, 100);
    assert_eq!(rest.total_tokens, 999_900);
    assert_eq!(rest.input_tokens + rest.output_tokens, rest.total_tokens);
}

#[test]
fn what_the_gateway_served_is_shared_by_the_lines_that_name_the_model_in_order() {
    let t = totals(vec![
        line(Some("openai"), "own.openai.gpt-5", 100, 0),
        line(None, "own.openai.gpt-5", 100, 0),
    ]);
    // 150 served: one line is free, the other is half free
    assert_eq!(
        platform_tokens(&t, &served(&[("own.openai.gpt-5", 150)])),
        50
    );
}

#[test]
fn a_served_fact_covers_the_model_it_names_and_no_other_line() {
    let t = totals(vec![
        line(Some("openai"), "own.openai.gpt-5", 10, 10),
        line(Some("openai"), "own.openai.other", 7, 3),
        line(Some("openai"), "gpt-5", 10, 10),
    ]);
    let s = served(&[("own.openai.gpt-5", 20), ("gpt-5", 20)]);
    let priced = price_month_served(None, &t, &s);
    let price_of = |model: &str| {
        priced
            .models
            .iter()
            .find(|l| l.usage.model == model)
            .unwrap()
            .price
    };
    assert_eq!(
        price_of("own.openai.gpt-5"),
        LinePrice::Priced(Micros::ZERO)
    );
    assert!(matches!(
        price_of("own.openai.other"),
        LinePrice::Unpriced(_)
    ));
    // a plain platform model name is never zero-priced by a served fact: only an own id can be
    assert!(matches!(price_of("gpt-5"), LinePrice::Unpriced(_)));
    assert_eq!(platform_tokens(&t, &s), 10 + 20);
}
