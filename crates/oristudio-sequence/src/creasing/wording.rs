//! The wording rules of spec 6.5, as a checker over the English the step data
//! renders.
//!
//! An instruction names edges, corners, existing creases, lettered points and
//! visible flaps. It never gives a length, an angle or a coordinate, and a
//! fraction may appear only as a description after the construction that finds
//! it. Three entry points apply the rules to the three kinds of text a step
//! carries: [`check_instruction`] (the construction sentence), [`check_description`]
//! (what the construction found, where a fraction is allowed) and
//! [`check_label`] (the "Approximate" and "By eye" labels, where an error
//! percentage is allowed).

/// What a text broke.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{rule}: {found:?}")]
pub struct WordingError {
    pub rule: Rule,
    pub found: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// A unit of length or angle, or a tool that measures.
    Measurement,
    /// A pair of coordinates, or a decimal number.
    Coordinate,
    /// A fraction outside a description.
    Fraction,
    /// A percentage outside a label.
    Percentage,
}

impl std::fmt::Display for Rule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Rule::Measurement => "measurement word",
            Rule::Coordinate => "coordinate or decimal",
            Rule::Fraction => "fraction outside a description",
            Rule::Percentage => "percentage outside a label",
        })
    }
}

const MEASUREMENT_WORDS: &[&str] = &[
    "mm",
    "cm",
    "km",
    "millimetre",
    "millimetres",
    "millimeter",
    "millimeters",
    "centimetre",
    "centimetres",
    "centimeter",
    "centimeters",
    "metre",
    "metres",
    "meter",
    "meters",
    "inch",
    "inches",
    "degree",
    "degrees",
    "deg",
    "radian",
    "radians",
    "ruler",
    "protractor",
    "template",
    "measure",
    "measured",
    "measuring",
    "measurement",
    "coordinate",
    "coordinates",
];

const FRACTION_WORDS: &[&str] = &[
    "half",
    "halves",
    "third",
    "thirds",
    "quarter",
    "quarters",
    "fifth",
    "fifths",
    "sixth",
    "sixths",
    "seventh",
    "sevenths",
    "eighth",
    "eighths",
    "ninth",
    "ninths",
    "tenth",
    "tenths",
    "twelfth",
    "twelfths",
    "sixteenth",
    "sixteenths",
];

/// A construction sentence: no measurement, no coordinate, no fraction, no
/// percentage.
pub fn check_instruction(text: &str) -> Result<(), WordingError> {
    scan(text, Allow::NOTHING)
}

/// A description of what a construction found: fractions allowed.
pub fn check_description(text: &str) -> Result<(), WordingError> {
    scan(
        text,
        Allow {
            fractions: true,
            percentages: false,
        },
    )
}

/// A label such as "Approximate" or "By eye" and its error: percentages
/// allowed, fractions not.
pub fn check_label(text: &str) -> Result<(), WordingError> {
    scan(
        text,
        Allow {
            fractions: false,
            percentages: true,
        },
    )
}

#[derive(Clone, Copy)]
struct Allow {
    fractions: bool,
    percentages: bool,
}

impl Allow {
    const NOTHING: Allow = Allow {
        fractions: false,
        percentages: false,
    };
}

fn broke(rule: Rule, found: impl Into<String>) -> Result<(), WordingError> {
    Err(WordingError {
        rule,
        found: found.into(),
    })
}

fn scan(text: &str, allow: Allow) -> Result<(), WordingError> {
    if let Some(mark) = text.chars().find(|c| matches!(c, '°' | '′' | '″' | 'º')) {
        return broke(Rule::Measurement, mark);
    }
    if !allow.percentages && text.contains('%') {
        return broke(Rule::Percentage, "%");
    }
    if let Some(pair) = bracketed_number_pair(text) {
        return broke(Rule::Coordinate, pair);
    }
    if let Some(assignment) = axis_assignment(text) {
        return broke(Rule::Coordinate, assignment);
    }
    for token in tokens(text) {
        match token {
            Token::Number {
                text: number,
                percent,
                ..
            } if number.contains('.') && !(percent && allow.percentages) => {
                return broke(Rule::Coordinate, number);
            }
            Token::Number {
                text: number,
                slash: true,
                ..
            } if !allow.fractions => {
                return broke(Rule::Fraction, number);
            }
            Token::Word(word) => {
                if MEASUREMENT_WORDS.contains(&word.as_str()) {
                    return broke(Rule::Measurement, word);
                }
                if !allow.fractions && FRACTION_WORDS.contains(&word.as_str()) {
                    return broke(Rule::Fraction, word);
                }
            }
            Token::Number { .. } => {}
        }
    }
    Ok(())
}

enum Token {
    Word(String),
    /// A run of digits, with `.` or `/` joining digit runs; `slash` when the
    /// run contained a `/`.
    Number {
        text: String,
        slash: bool,
        /// Followed by `%`.
        percent: bool,
    },
}

/// Words and numbers, split where letters meet digits, so "5cm" is `5` and
/// `cm`.
fn tokens(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let start = i;
            let mut slash = false;
            while i < chars.len() {
                let here = chars[i];
                let joins = matches!(here, '.' | '/')
                    && i + 1 < chars.len()
                    && chars[i + 1].is_ascii_digit()
                    && i > start;
                if here.is_ascii_digit() || joins {
                    slash |= here == '/';
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(Token::Number {
                text: chars[start..i].iter().collect(),
                slash,
                percent: chars.get(i) == Some(&'%'),
            });
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            out.push(Token::Word(
                chars[start..i].iter().collect::<String>().to_lowercase(),
            ));
        } else {
            i += 1;
        }
    }
    out
}

/// `(0.5, 0.25)`, `[1, 2]` or `<1;2>`: two numbers in a bracket.
fn bracketed_number_pair(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    for (open, close) in [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')] {
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == open
                && let Some(end) = chars[i..].iter().position(|&c| c == close)
            {
                let inner: String = chars[i + 1..i + end].iter().collect();
                let parts: Vec<&str> = inner.split([',', ';']).collect();
                if parts.len() >= 2 && parts.iter().all(|p| is_number(p.trim())) {
                    return Some(chars[i..=i + end].iter().collect());
                }
                i += end;
            }
            i += 1;
        }
    }
    None
}

fn is_number(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    !digits.is_empty()
        && digits.chars().any(|c| c.is_ascii_digit())
        && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// `x = 1`, `y=0.5`.
fn axis_assignment(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if !matches!(c, 'x' | 'y' | 'X' | 'Y') {
            continue;
        }
        let before_ok = i == 0 || !chars[i - 1].is_alphanumeric();
        let mut j = i + 1;
        while j < chars.len() && chars[j] == ' ' {
            j += 1;
        }
        if before_ok && j < chars.len() && chars[j] == '=' {
            let mut k = j + 1;
            while k < chars.len() && chars[k] == ' ' {
                k += 1;
            }
            if k < chars.len() && (chars[k].is_ascii_digit() || chars[k] == '-') {
                return Some(chars[i..=k].iter().collect());
            }
        }
    }
    None
}
