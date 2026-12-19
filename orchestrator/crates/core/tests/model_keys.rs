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
fn an_own_model_id_names_its_provider_and_its_model() {
    assert_eq!(own_model_id("openai", "gpt-5"), "own/openai/gpt-5");
    assert_eq!(
        parse_own_model("own/openai/gpt-5"),
        Some(("openai", "gpt-5"))
    );
    // the model may hold a slash of its own (OpenRouter names its models `vendor/name`)
    assert_eq!(
        parse_own_model("own/openrouter/vendor/name"),
        Some(("openrouter", "vendor/name"))
    );
    for not in [
        "gpt-5",
        "own/",
        "own/openai",
        "own/openai/",
        "own//x",
        "Own/openai/x",
        "org-acme/x",
    ] {
        assert_eq!(parse_own_model(not), None, "{not:?}");
        assert!(!is_own_model(not) || not.starts_with("own/"), "{not:?}");
    }
    assert!(is_own_model("own/openai/gpt-5"));
    assert!(!is_own_model("org-acme/gpt-5"));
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

#[test]
fn a_line_on_the_persons_own_key_costs_nothing_and_is_not_unpriced() {
    let priced = price_month(
        None,
        &totals(vec![line(Some("openai"), "own/openai/gpt-5", 1_000, 500)]),
    );
    assert_eq!(priced.models[0].price, LinePrice::Priced(Micros::ZERO));
    assert_eq!(priced.total.amount, Micros::ZERO);
    assert!(
        priced.total.complete,
        "an own line is priced at zero, not missing"
    );
    assert!(priced.total.unpriced.models.is_empty());
}

#[test]
fn a_platform_line_beside_an_own_line_is_still_unpriced_without_a_price() {
    let priced = price_month(
        None,
        &totals(vec![
            line(Some("openai"), "own/openai/gpt-5", 10, 10),
            line(Some("openai"), "gpt-5", 10, 10),
        ]),
    );
    assert!(!priced.total.complete);
    assert_eq!(priced.total.unpriced.models.len(), 1);
    assert_eq!(priced.total.unpriced.models[0].model, "gpt-5");
}

#[test]
fn the_tokens_a_person_spent_on_their_own_key_are_not_the_platforms_allowance() {
    let t = totals(vec![
        line(Some("openai"), "own/openai/gpt-5", 700, 300),
        line(Some("p"), "m", 20, 10),
    ]);
    assert_eq!(platform_tokens(&t), 30);
}
