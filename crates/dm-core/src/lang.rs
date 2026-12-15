//! The language of user-facing text: Turkish or English (the user's choice in Settings,
//! or Windows' display language).
//!
//! One process-wide current language, set by the app when settings load or change and by
//! the helper from the job it receives. Every user-facing text is written in both languages
//! through [`t!`](crate::t) (a `String`, with `format!` captures) or [`ts!`](crate::ts) (a
//! `&'static str`). `detail` fields and logs stay English and do not use these.
//!
//! Tests pick a language for one thread with [`with`], so parallel tests do not race on
//! the global. Nothing set means Turkish.

use std::{
    cell::Cell,
    sync::atomic::{AtomicU8, Ordering},
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Language {
    Tr,
    En,
}

const UNSET: u8 = 0;

impl Language {
    const fn code(self) -> u8 {
        match self {
            Language::Tr => 1,
            Language::En => 2,
        }
    }

    const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Language::Tr),
            2 => Some(Language::En),
            _ => None,
        }
    }
}

static GLOBAL: AtomicU8 = AtomicU8::new(UNSET);

thread_local! {
    static OVERRIDE: Cell<Option<Language>> = const { Cell::new(None) };
}

/// The language user-facing text is written in now: this thread's override, else the
/// process-wide language, else Turkish.
pub fn current() -> Language {
    OVERRIDE
        .with(Cell::get)
        .or_else(|| Language::from_code(GLOBAL.load(Ordering::Relaxed)))
        .unwrap_or(Language::Tr)
}

/// Sets the process-wide language.
pub fn set_global(lang: Language) {
    GLOBAL.store(lang.code(), Ordering::Relaxed);
}

/// Runs `f` with `lang` as this thread's language, then restores the previous one (also
/// when `f` panics).
pub fn with<R>(lang: Language, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Language>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.with(|o| o.set(self.0));
        }
    }
    let _restore = Restore(OVERRIDE.with(|o| o.replace(Some(lang))));
    f()
}

/// The language to use: the user's choice, or with none, Turkish when Windows' display
/// language is Turkish and English otherwise.
pub fn resolve(pref: Option<Language>, windows_turkish: bool) -> Language {
    pref.unwrap_or(if windows_turkish {
        Language::Tr
    } else {
        Language::En
    })
}

/// A fixed text in both languages, for `const` data such as source descriptors, where
/// [`ts!`](crate::ts) cannot run. [`Text::get`] picks the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text {
    pub tr: &'static str,
    pub en: &'static str,
}

impl Text {
    pub const fn new(tr: &'static str, en: &'static str) -> Self {
        Self { tr, en }
    }

    /// A text that reads the same in both languages (a name, an empty test value).
    pub const fn same(text: &'static str) -> Self {
        Self { tr: text, en: text }
    }

    pub fn get(self) -> &'static str {
        match current() {
            Language::Tr => self.tr,
            Language::En => self.en,
        }
    }
}

/// A user-facing text in the current language, as a `String`. Both literals are `format!`
/// strings, so inline captures (`{name}`) work: `t!(tr: "{n} sürücü", en: "{n} drivers")`.
#[macro_export]
macro_rules! t {
    (tr: $tr:literal, en: $en:literal $(,)?) => {
        match $crate::lang::current() {
            $crate::lang::Language::Tr => ::std::format!($tr),
            $crate::lang::Language::En => ::std::format!($en),
        }
    };
}

/// A fixed user-facing text in the current language, as a `&'static str`.
#[macro_export]
macro_rules! ts {
    (tr: $tr:literal, en: $en:literal $(,)?) => {
        match $crate::lang::current() {
            $crate::lang::Language::Tr => $tr,
            $crate::lang::Language::En => $en,
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_unless_told_otherwise() {
        assert_eq!(current(), Language::Tr);
        assert_eq!(ts!(tr: "Kaydet", en: "Save"), "Kaydet");
    }

    #[test]
    fn with_picks_the_language_and_restores_it() {
        let x = 1;
        let text = with(Language::En, || t!(tr: "a {x}", en: "b {x}"));
        assert_eq!(text, "b 1");
        assert_eq!(current(), Language::Tr);
        let nested = with(Language::En, || {
            with(Language::Tr, || ts!(tr: "evet", en: "yes"));
            ts!(tr: "evet", en: "yes")
        });
        assert_eq!(nested, "yes");
    }

    #[test]
    fn with_restores_after_a_panic() {
        let result = std::panic::catch_unwind(|| with(Language::En, || panic!("boom")));
        assert!(result.is_err());
        assert_eq!(current(), Language::Tr);
    }

    #[test]
    fn text_follows_the_language() {
        const T: Text = Text::new("Hiçbir şey", "Nothing");
        assert_eq!(T.get(), "Hiçbir şey");
        assert_eq!(with(Language::En, || T.get()), "Nothing");
        assert_eq!(with(Language::En, || Text::same("Dell").get()), "Dell");
    }

    #[test]
    fn resolve_prefers_the_choice_then_windows() {
        assert_eq!(resolve(None, true), Language::Tr);
        assert_eq!(resolve(None, false), Language::En);
        assert_eq!(resolve(Some(Language::En), true), Language::En);
        assert_eq!(resolve(Some(Language::Tr), false), Language::Tr);
    }

    #[test]
    fn serialises_as_lowercase_codes() {
        assert_eq!(serde_json::to_string(&Language::En).unwrap(), "\"en\"");
        assert_eq!(
            serde_json::from_str::<Language>("\"tr\"").unwrap(),
            Language::Tr
        );
    }
}
