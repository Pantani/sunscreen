//! Shared identifier validation for project, program, and symbol names.
//!
//! Several commands validate user-supplied names with the same three-step
//! shape (non-empty, allowed first character, allowed body characters). This
//! module centralizes that logic so the rules live in one place and callers
//! avoid the `value.chars().next().unwrap()` idiom.

use crate::error::SunscreenError;

/// Character rules for a validated identifier. The human-readable `what`
/// label is passed separately to [`validate`] because callers reuse it with
/// different subjects ("project name", "field name", ...).
pub(crate) struct IdentSpec {
    /// Whether a leading `_` is accepted as the first character.
    pub allow_leading_underscore: bool,
    /// Whether `-` is accepted inside the identifier body.
    pub allow_dash: bool,
}

impl IdentSpec {
    fn first_ok(&self, c: char) -> bool {
        c.is_ascii_alphabetic() || (self.allow_leading_underscore && c == '_')
    }

    fn body_ok(&self, c: char) -> bool {
        c.is_ascii_alphanumeric() || c == '_' || (self.allow_dash && c == '-')
    }

    fn first_requirement(&self) -> &'static str {
        if self.allow_leading_underscore {
            "a letter or `_`"
        } else {
            "an ASCII letter"
        }
    }

    fn body_requirement(&self) -> &'static str {
        if self.allow_dash {
            "letters, digits, `-`, and `_`"
        } else {
            "letters, digits, and `_`"
        }
    }
}

/// Validate `value` as an identifier under `spec`, using `what` to describe
/// the subject in any error message. Never panics on empty input.
pub(crate) fn validate(value: &str, what: &str, spec: &IdentSpec) -> Result<(), SunscreenError> {
    let Some(first) = value.chars().next() else {
        return Err(SunscreenError::UserInput(format!("{what} is empty")));
    };
    if !spec.first_ok(first) {
        return Err(SunscreenError::UserInput(format!(
            "{what} `{value}` must start with {}",
            spec.first_requirement()
        )));
    }
    if !value.chars().all(|c| spec.body_ok(c)) {
        return Err(SunscreenError::UserInput(format!(
            "{what} `{value}` may only contain {}",
            spec.body_requirement()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: IdentSpec = IdentSpec {
        allow_leading_underscore: false,
        allow_dash: true,
    };
    const SYMBOL: IdentSpec = IdentSpec {
        allow_leading_underscore: true,
        allow_dash: false,
    };

    #[test]
    fn empty_is_rejected_without_panic() {
        let err = validate("", "project name", &NAME).unwrap_err();
        assert_eq!(err.to_string(), "invalid input: project name is empty");
    }

    #[test]
    fn name_spec_allows_dash_but_not_leading_underscore() {
        assert!(validate("my-app_1", "project name", &NAME).is_ok());
        assert!(validate("_app", "project name", &NAME).is_err());
        assert!(validate("1app", "project name", &NAME).is_err());
    }

    #[test]
    fn symbol_spec_allows_leading_underscore_but_not_dash() {
        assert!(validate("_Vault1", "field name", &SYMBOL).is_ok());
        assert!(validate("has-dash", "field name", &SYMBOL).is_err());
    }

    #[test]
    fn messages_name_the_subject() {
        let err = validate("1x", "program name", &NAME).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid input: program name `1x` must start with an ASCII letter"
        );
        let err = validate("a b", "program name", &NAME).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid input: program name `a b` may only contain letters, digits, `-`, and `_`"
        );
    }
}
