//! The user's API key, held only for one call. Never logged, never in `Debug` output,
//! never returned to the webview; its bytes are overwritten when it is dropped.

use dm_core::ts;
use std::fmt;

use dm_core::error::{AppError, ErrorCode};

/// The longest key accepted, in characters.
pub const MAX_KEY_CHARS: usize = 512;

pub struct ApiKey(String);

impl ApiKey {
    /// Checks a key the user typed: surrounding whitespace is trimmed; an empty key, one
    /// over [`MAX_KEY_CHARS`] characters, or one with whitespace, control or non-ASCII
    /// characters inside is refused with `InvalidInput` (it could not go into an HTTP
    /// header). The error never repeats the key.
    pub fn parse(input: &str) -> Result<Self, AppError> {
        let trimmed = input.trim();
        let refuse = |why: &str| {
            Err(AppError::new(
                ErrorCode::InvalidInput,
                ts!(tr: "Bu API anahtarı geçerli değil.", en: "This API key is not valid."),
            )
            .with_detail(why.to_owned()))
        };
        if trimmed.is_empty() {
            return refuse("the key is empty");
        }
        if trimmed.chars().count() > MAX_KEY_CHARS {
            return refuse("the key is longer than 512 characters");
        }
        if !trimmed.bytes().all(|b| b.is_ascii_graphic()) {
            return refuse("the key has spaces, control or non-ASCII characters");
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// The key for the `x-api-key` header.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

impl Drop for ApiKey {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
        std::hint::black_box(&bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_trimmed_and_checked_without_echoing_them() {
        let key = ApiKey::parse("  sk-ant-api03-abcDEF_123-xyz \n").unwrap();
        assert_eq!(key.expose(), "sk-ant-api03-abcDEF_123-xyz");
        assert!(!format!("{key:?}").contains("abc"));
        for bad in [
            "",
            "   ",
            "sk-ant key",
            "sk-ant\tkey",
            "sk-ant\u{7}key",
            "sk-ant-ünï",
            &"k".repeat(513),
        ] {
            let err = ApiKey::parse(bad).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidInput, "{bad:?}");
            if bad.len() > 3 {
                assert!(!err.to_string().contains(bad.trim()), "{err}");
                assert!(!err.detail.unwrap_or_default().contains(bad.trim()));
            }
        }
        assert!(ApiKey::parse(&"k".repeat(512)).is_ok());
    }
}
