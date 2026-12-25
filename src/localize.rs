// SPDX-License-Identifier: GPL-3.0-only

use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use i18n_embed::unic_langid::LanguageIdentifier;
use i18n_embed::{I18nAssets, I18nEmbedError, LanguageLoader};
use rust_embed::RustEmbed;
use std::sync::LazyLock;

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

pub static LANGUAGE_LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let loader: FluentLanguageLoader = fluent_language_loader!();

    loader
        .load_fallback_language(&Localizations)
        .expect("Error while loading fallback language");

    loader
});

#[macro_export]
macro_rules! fl {
    ($message_id:literal) => {{
        i18n_embed_fl::fl!($crate::localize::LANGUAGE_LOADER, $message_id)
    }};

    ($message_id:literal, $($args:expr),*) => {{
        i18n_embed_fl::fl!($crate::localize::LANGUAGE_LOADER, $message_id, $($args), *)
    }};
}

pub fn localize() {
    let requested_languages = i18n_embed::DesktopLanguageRequester::requested_languages();

    if let Err(error) = select(&LANGUAGE_LOADER, &Localizations, &requested_languages) {
        tracing::error!("Error while loading language for WMDE Calculator {}", error);
    }
}

fn select(
    loader: &FluentLanguageLoader,
    strings: &dyn I18nAssets,
    requested_languages: &[LanguageIdentifier],
) -> Result<(), I18nEmbedError> {
    let selected = i18n_embed::select(loader, strings, requested_languages);
    // Bidi isolation marks around arguments would reach the window title and the panel as
    // visible boxes. Loading a language turns them on again, so this comes after it.
    loader.set_use_isolating(false);
    selected.map(|_| ())
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::collections::HashMap;

    use super::*;

    /// None of the calculator's own strings takes an argument yet.
    struct WithArgument;

    impl I18nAssets for WithArgument {
        fn get_files(&self, path: &str) -> Vec<Cow<'_, [u8]>> {
            let string: &[u8] = match path {
                "en/wmde_calc.ftl" => b"rounded = To { $digits } digits",
                "uk/wmde_calc.ftl" => "rounded = До { $digits } знаків".as_bytes(),
                _ => return Vec::new(),
            };
            vec![Cow::Borrowed(string)]
        }

        fn filenames_iter(&self) -> Box<dyn Iterator<Item = String> + '_> {
            Box::new(
                ["en", "uk"]
                    .map(|language| format!("{language}/wmde_calc.ftl"))
                    .into_iter(),
            )
        }
    }

    #[test]
    fn arguments_carry_no_isolation_marks() {
        for (language, text) in [("en", "To 16 digits"), ("uk", "До 16 знаків")] {
            let loader: FluentLanguageLoader = fluent_language_loader!();
            select(&loader, &WithArgument, &[language.parse().unwrap()]).unwrap();
            let arguments = HashMap::from([("digits", "16")]);
            assert_eq!(loader.get_args("rounded", arguments), text);
        }
    }
}
