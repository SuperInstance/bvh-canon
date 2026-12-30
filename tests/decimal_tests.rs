//! The exact decimal rules, with the vectors the contract declares.

use bvh_canon::decimal::{Decimal, DecimalError};

fn canonical(text: &str) -> String {
    Decimal::parse(text)
        .unwrap_or_else(|e| panic!("{text:?} should parse: {e:?}"))
        .canonical_text()
}

#[test]
fn the_worked_examples_of_the_contract_hold() {
    let cases = [
        ("0.0000", "0"),
        ("-0.0000", "0"),
        ("15.70580", "15.7058"),
        ("-3.64953", "-3.64953"),
        ("90", "90"),
        ("0.5", "0.5"),
        ("0.50", "0.5"),
        ("3.0", "3"),
        ("1e-3", "0.001"),
        ("1.5E2", "150"),
    ];
    for (input, expected) in cases {
        assert_eq!(canonical(input), expected, "for {input:?}");
    }
}

#[test]
fn a_number_is_itself_after_one_round() {
    for text in [
        "0",
        "-0",
        "1",
        "-1",
        "0.1",
        "12.75",
        "1e10",
        "-2.5e-3",
        "999999999999",
    ] {
        let once = canonical(text);
        let twice = canonical(&once);
        assert_eq!(once, twice, "for {text:?}");
    }
}

#[test]
fn spellings_of_one_value_share_one_text() {
    assert_eq!(canonical("0.5"), canonical("5e-1"));
    assert_eq!(canonical("100"), canonical("1e2"));
    assert_eq!(canonical("0.001"), canonical("1e-3"));
    assert_eq!(canonical("-2.5"), canonical("-2.500"));
}

#[test]
fn malformed_numbers_are_refused() {
    for text in [
        "", ".", "1.", ".5", "abc", "1e", "1e+", "--1", "1.2.3", "1e1e1", "0x10", "inf", "nan",
        "1 2",
    ] {
        assert_eq!(
            Decimal::parse(text),
            Err(DecimalError::Malformed),
            "for {text:?}"
        );
    }
}

#[test]
fn out_of_range_numbers_are_refused() {
    // The exponent range is declared in the contract.
    assert_eq!(Decimal::parse("1e61"), Err(DecimalError::Range));
    assert_eq!(Decimal::parse("1e-61"), Err(DecimalError::Range));
    assert!(Decimal::parse("1e60").is_ok());
    assert!(Decimal::parse("1e-60").is_ok());
    // A mantissa that does not fit in an i128.
    let huge = "9".repeat(40);
    assert_eq!(Decimal::parse(&huge), Err(DecimalError::Range));
}

#[test]
fn a_negative_zero_loses_its_sign() {
    let value = Decimal::parse("-0.0").unwrap();
    assert!(value.is_zero());
    assert_eq!(value.canonical_text(), "0");
}
