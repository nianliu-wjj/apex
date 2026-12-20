//! Media feature boundaries, conjunction, negation and malformed input.

use apex::components::css::{ColorScheme, MediaEnv, MediaQuery};

#[test]
fn all_features_match_inclusive_boundaries_and_negation() -> Result<(), Box<dyn std::error::Error>>
{
    let env = MediaEnv::with_all(800.0, 600.0, 2.0, ColorScheme::Dark, true);
    for query in [
        "",
        "all",
        "screen",
        "(min-width: 800px)",
        "(max-width: 800px)",
        "(min-height: 600)",
        "(max-height: 600px)",
        "(prefers-color-scheme: dark)",
        "(prefers-reduced-motion: reduce)",
        "(min-resolution: 2dppx)",
        "(min-resolution: 2x)",
        "screen and (min-width: 800px) and (min-height: 600px)",
    ] {
        let parsed = MediaQuery::parse(query)?;
        assert!(parsed.matches(&env), "{query}");
        assert!(!parsed.is_negated());
        if !query.is_empty() {
            assert!(!MediaQuery::parse(&format!("not {query}"))?.matches(&env));
        }
    }
    for query in [
        "(min-width: 801px)",
        "(max-width: 799px)",
        "(min-height: 601px)",
        "(max-height: 599px)",
        "(prefers-color-scheme: light)",
        "(prefers-reduced-motion: no-preference)",
        "(min-resolution: 3dppx)",
    ] {
        assert!(!MediaQuery::parse(query)?.matches(&env), "{query}");
    }
    Ok(())
}

#[test]
fn unsupported_features_and_malformed_values_return_errors() {
    for input in [
        "print",
        "min-width: 800px",
        "(min-width)",
        "(min-width: bad)",
        "(unknown: 1)",
        "(prefers-color-scheme: blue)",
        "(prefers-reduced-motion: maybe)",
        "(min-resolution: bad)",
    ] {
        assert!(MediaQuery::parse(input).is_err(), "{input}");
    }
}
