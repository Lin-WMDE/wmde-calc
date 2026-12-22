// SPDX-License-Identifier: GPL-3.0-only

//! How numbers are written: rounding to what fits the window, the digits and separators of
//! the numeric locale, and reading back what was pasted.

use icu_decimal::DecimalFormatter;
use icu_decimal::options::DecimalFormatterOptions;
use icu_locale_core::Locale;

/// Significant digits the window shows and takes.
pub const DIGITS: usize = 16;

/// Zeros after the point a number may start with and still be written without an exponent
/// when its digits do not all fit: 1/300 is 0.0033333333333333, 1/3000 is 3.333333333333333e-4.
const LEADING_ZEROS: usize = 2;

/// The longest text read as a number. Every digit of it would be kept.
const PASTED: usize = 1000;

/// A decimal number as text: `0.digits * 10^point`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Decimal {
    negative: bool,
    /// Without zeros at either end; empty for zero.
    digits: String,
    point: i64,
}

impl Decimal {
    /// Reads `-12.50`, `.5`, `1.5e-7`, `1E19998`: ASCII digits and a dot.
    pub fn parse(text: &str) -> Option<Self> {
        let (negative, text) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (mantissa, exponent) = match text.split_once(['e', 'E']) {
            Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
            None => (text, 0),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if whole.is_empty() && fraction.is_empty()
            || !whole
                .bytes()
                .chain(fraction.bytes())
                .all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        let all = format!("{whole}{fraction}");
        let significant = all.trim_start_matches('0');
        let skipped = i64::try_from(all.len() - significant.len()).ok()?;
        let digits = significant.trim_end_matches('0').to_owned();
        if digits.is_empty() {
            return Some(Decimal {
                negative: false,
                digits,
                point: 0,
            });
        }
        let point = i64::try_from(whole.len())
            .ok()?
            .checked_sub(skipped)?
            .checked_add(exponent)?;
        Some(Decimal {
            negative,
            digits,
            point,
        })
    }

    /// The power of ten of the first digit.
    pub fn exponent(&self) -> i64 {
        if self.digits.is_empty() {
            0
        } else {
            self.point.saturating_sub(1)
        }
    }

    /// Every digit, for the library to read.
    pub fn exact(&self) -> String {
        if self.digits.is_empty() {
            return "0".to_owned();
        }
        let sign = if self.negative { "-" } else { "" };
        format!("{sign}{}", self.scientific('E'))
    }

    /// What the window shows: at most [`DIGITS`] significant digits.
    pub fn shown(&self) -> String {
        let mut rounded = self.rounded(DIGITS);
        if rounded.digits.is_empty() {
            return "0".to_owned();
        }
        let limit = i64::try_from(DIGITS).unwrap_or(i64::MAX);
        let mut fits = rounded.point <= limit;
        if rounded.point < 0 {
            let zeros = usize::try_from(rounded.point.unsigned_abs()).unwrap_or(usize::MAX);
            if zeros.saturating_add(rounded.digits.len()) > DIGITS {
                fits = zeros <= LEADING_ZEROS;
                if fits {
                    rounded = self.rounded(DIGITS - zeros);
                }
            }
        }
        let text = if fits {
            rounded.plain()
        } else {
            rounded.scientific('e')
        };
        if self.negative {
            format!("-{text}")
        } else {
            text
        }
    }

    /// Rounded to `count` significant digits, halves away from zero.
    fn rounded(&self, count: usize) -> Self {
        if self.digits.len() <= count {
            return self.clone();
        }
        let up = self.digits.as_bytes()[count] >= b'5';
        let mut digits = self.digits.as_bytes()[..count].to_vec();
        let mut point = self.point;
        if up {
            while digits.last() == Some(&b'9') {
                digits.pop();
            }
            if let Some(last) = digits.last_mut() {
                *last += 1;
            } else {
                digits.push(b'1');
                point += 1;
            }
        }
        while digits.last() == Some(&b'0') {
            digits.pop();
        }
        Decimal {
            negative: self.negative,
            digits: digits.into_iter().map(char::from).collect(),
            point,
        }
    }

    fn plain(&self) -> String {
        let digits = &self.digits;
        match usize::try_from(self.point) {
            Ok(0) | Err(_) => {
                let zeros = usize::try_from(self.point.unsigned_abs()).unwrap_or(0);
                format!("0.{}{digits}", "0".repeat(zeros))
            }
            Ok(point) if digits.len() <= point => {
                format!("{digits}{}", "0".repeat(point - digits.len()))
            }
            Ok(point) => format!("{}.{}", &digits[..point], &digits[point..]),
        }
    }

    fn scientific(&self, mark: char) -> String {
        let (first, rest) = self.digits.split_at(1);
        let dot = if rest.is_empty() { "" } else { "." };
        format!("{first}{dot}{rest}{mark}{:+}", self.exponent())
    }
}

/// The numeric locale of the window.
pub struct Style {
    formatter: DecimalFormatter,
    decimal: String,
    group: String,
}

impl Style {
    /// The numeric locale of the process, chosen the way `cosmic::units` chooses it.
    pub fn of_process() -> Self {
        let locale = ["LC_ALL", "LC_NUMERIC", "LANG"]
            .iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|value| !value.is_empty());
        Self::of(locale.as_deref().unwrap_or_default())
    }

    /// Of a POSIX locale name such as `uk_UA.UTF-8`; C, POSIX and anything unreadable are
    /// English.
    pub fn of(name: &str) -> Self {
        let name = name.split(['.', '@']).next().unwrap_or_default();
        let locale = match name {
            "" | "C" | "POSIX" => None,
            name => name.replacen('_', "-", 1).parse::<Locale>().ok(),
        }
        .unwrap_or(icu_locale_core::locale!("en"));
        let options = DecimalFormatterOptions::default();
        let formatter = DecimalFormatter::try_new((&locale).into(), options)
            .or_else(|_| DecimalFormatter::try_new(icu_locale_core::locale!("en").into(), options))
            .expect("the compiled ICU data carries English");
        let mut style = Style {
            formatter,
            decimal: String::new(),
            group: String::new(),
        };
        style.decimal = style.between("1.1");
        style.group = style.between("1111111");
        style
    }

    /// The first run of characters that are not digits in a printed number.
    fn between(&self, number: &str) -> String {
        self.grouped(number)
            .chars()
            .skip_while(|c| c.is_numeric())
            .take_while(|c| !c.is_numeric())
            .collect()
    }

    fn grouped(&self, number: &str) -> String {
        match icu_decimal::input::Decimal::try_from_str(number) {
            Ok(decimal) => self.formatter.format(&decimal).to_string(),
            Err(error) => {
                tracing::error!("{number} cannot be written in the locale: {error}");
                number.to_owned()
            }
        }
    }

    /// `1234.5` as `1 234,5`; what is being typed keeps its zeros and its lone point at the end.
    pub fn number(&self, text: &str) -> String {
        let (mantissa, exponent) = match text.split_once('e') {
            Some((mantissa, exponent)) => (mantissa, format!("e{exponent}")),
            None => (text, String::new()),
        };
        let (mantissa, point) = match mantissa.strip_suffix('.') {
            Some(whole) => (whole, self.decimal.as_str()),
            None => (mantissa, ""),
        };
        format!("{}{point}{exponent}", self.grouped(mantissa))
    }

    /// `1234.5` as `1234,5`: for the clipboard, without groups.
    pub fn plain(&self, text: &str) -> String {
        text.replace('.', &self.decimal)
    }

    /// The decimal separator, for its key.
    pub fn decimal(&self) -> &str {
        &self.decimal
    }

    /// Reads a number written in this locale or with a dot, groups and all. The result is
    /// what [`Decimal::parse`] reads. Several numbers in lines or columns are not one.
    pub fn read(&self, text: &str) -> Option<String> {
        let text = text.trim();
        if text.len() > PASTED || text.contains(['\n', '\r', '\t']) {
            return None;
        }
        let mut number: String = text
            .trim_start_matches('+')
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '\u{2019}' | '_'))
            .map(|c| if c == '\u{2212}' { '-' } else { c })
            .collect();
        let last = number.rfind(['.', ',']);
        if let Some(last) = last {
            let mark = number[last..].chars().next()?;
            let other = if mark == '.' { ',' } else { '.' };
            // The last separator is the decimal one, unless it repeats or is the one the
            // locale groups with and there is no other to be the decimal one.
            let groups = number.matches(mark).count() > 1
                || self.group.starts_with(mark) && !number.contains(other);
            let whole: String = number[..last]
                .chars()
                .filter(|c| !matches!(c, '.' | ','))
                .collect();
            let rest = number[last + 1..].to_owned();
            number = if groups {
                whole + &rest
            } else {
                format!("{whole}.{rest}")
            };
        }
        Decimal::parse(&number).map(|_| number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        Decimal::parse(text).expect("a number").shown()
    }

    #[test]
    fn sixteen_digits_and_no_more() {
        assert_eq!(
            shown("0.3333333333333333333333333333"),
            "0.3333333333333333"
        );
        assert_eq!(
            shown("0.6666666666666666666666666666"),
            "0.6666666666666667"
        );
        assert_eq!(shown("2.000000000000000000000000000"), "2");
        assert_eq!(shown("1.99999999999999999999999"), "2");
        assert_eq!(shown("9999999999999999"), "9999999999999999");
        assert_eq!(shown("-1234.50"), "-1234.5");
        assert_eq!(shown("-0.000"), "0");
    }

    #[test]
    fn what_does_not_fit_takes_an_exponent() {
        assert_eq!(shown("10000000000000000"), "1e+16");
        assert_eq!(shown("99999999999999999"), "1e+17");
        assert_eq!(shown("1.5E19998"), "1.5e+19998");
        assert_eq!(shown("1E-40"), "1e-40");
        assert_eq!(shown("0.0000000000000001"), "0.0000000000000001");
        assert_eq!(shown("0.00000000000000001"), "1e-17");
    }

    #[test]
    fn small_fractions_keep_a_few_zeros() {
        assert_eq!(shown("0.003333333333333333333333"), "0.0033333333333333");
        assert_eq!(shown("0.0003333333333333333333333"), "3.333333333333333e-4");
        assert_eq!(shown("0.0025"), "0.0025");
        assert_eq!(shown("0.00000025"), "0.00000025");
    }

    #[test]
    fn exact_text_keeps_every_digit() {
        let exact = |text: &str| Decimal::parse(text).expect("a number").exact();
        assert_eq!(exact("-12.50"), "-1.25E+1");
        assert_eq!(exact("0"), "0");
        assert_eq!(
            exact("12345678901234567890.123"),
            "1.2345678901234567890123E+19"
        );
    }

    #[test]
    fn not_numbers() {
        for text in [
            "",
            "-",
            ".",
            "1.2.3",
            "5a",
            "1e",
            "e5",
            "0x10",
            "1e99999999999999999999",
        ] {
            assert_eq!(Decimal::parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_locale_writes_groups_and_the_decimal_separator() {
        let uk = Style::of("uk_UA.UTF-8");
        assert_eq!(uk.number("1234567.50"), "1\u{a0}234\u{a0}567,50");
        assert_eq!(uk.number("0."), "0,");
        assert_eq!(uk.number("-1.5e+20"), "-1,5e+20");
        assert_eq!(uk.plain("1234.5"), "1234,5");
        assert_eq!(uk.decimal(), ",");
        let en = Style::of("C");
        assert_eq!(en.number("1234567.5"), "1,234,567.5");
        assert_eq!(en.decimal(), ".");
    }

    #[test]
    fn pasted_numbers() {
        let uk = Style::of("uk_UA.UTF-8");
        assert_eq!(uk.read(" 1\u{a0}234,5\n").as_deref(), Some("1234.5"));
        assert_eq!(uk.read("1.234").as_deref(), Some("1.234"));
        assert_eq!(uk.read("1.234.567").as_deref(), Some("1234567"));
        assert_eq!(uk.read("1,234.5").as_deref(), Some("1234.5"));
        assert_eq!(uk.read("1.234,5").as_deref(), Some("1234.5"));
        assert_eq!(uk.read("\u{2212}7").as_deref(), Some("-7"));
        assert_eq!(uk.read("1e+20").as_deref(), Some("1e+20"));
        assert_eq!(uk.read("2+2"), None);
        assert_eq!(uk.read("2\n3"), None);
        assert_eq!(uk.read("2\t3"), None);
        assert_eq!(uk.read(&"1".repeat(PASTED + 1)), None);
        assert_eq!(uk.read("text"), None);
        let en = Style::of("en_US.UTF-8");
        assert_eq!(en.read("1,234").as_deref(), Some("1234"));
        assert_eq!(en.read("1.5").as_deref(), Some("1.5"));
    }
}
