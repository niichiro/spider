//! The `@name` syntax: where a message addresses a member, and how a name
//! that is being typed is completed.

use std::ops::Range;

use crate::model::Member;

/// A mention that is being typed: the text ends with `@` and the start of a
/// name.
#[derive(Debug, PartialEq)]
pub struct Query<'a> {
    /// The text before the `@`.
    pub before: &'a str,
    /// What is typed after the `@`, possibly nothing yet.
    pub typed: &'a str,
}

/// What the composer holds after a suggestion was taken.
#[derive(Debug, PartialEq)]
pub struct Completion {
    /// The whole text, with the mention finished and a space after it.
    pub text: String,
    /// Where the cursor belongs, in bytes from the start of `text`.
    pub caret: usize,
}

/// The mention at the very end of `text`, if any.
pub fn query(text: &str) -> Option<Query<'_>> {
    // The first character that is not part of a name has to be the `@`.
    let (at, c) = text.char_indices().rev().find(|(_, c)| !is_word(*c))?;
    if c != '@' {
        return None;
    }
    let before = &text[..at];
    opens_mention(before).then(|| Query {
        before,
        typed: &text[at + 1..],
    })
}

/// The members a typed `@` can grow into, in the order they were given: those
/// whose short name or full name begins with `typed`, whatever the case.
pub fn suggestions<'a>(members: &'a [Member], typed: &str) -> Vec<&'a Member> {
    members
        .iter()
        .filter(|member| starts_with(&member.name, typed) || starts_with(&member.full_name, typed))
        .collect()
}

/// `text` with the mention being typed at its end grown into `name`. Text
/// that does not end in one is returned as it is.
pub fn complete(text: &str, name: &str) -> Completion {
    let Some(query) = query(text) else {
        return Completion {
            text: text.into(),
            caret: text.len(),
        };
    };
    let mut completed = String::with_capacity(query.before.len() + name.len() + 2);
    completed.push_str(query.before);
    completed.push('@');
    completed.push_str(name);
    completed.push(' ');
    let caret = completed.len();
    Completion {
        text: completed,
        caret,
    }
}

/// Where `text` addresses `name` with an `@`. The `@` has to start a word and
/// the name has to end it: `@tim` is not Timur, and `mail@tim` addresses
/// nobody.
pub fn ranges<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    text.match_indices('@').filter_map(move |(at, _)| {
        if !opens_mention(&text[..at]) {
            return None;
        }
        let rest = strip_ignore_case(&text[at + 1..], name)?;
        rest.chars()
            .next()
            .is_none_or(|c| !is_word(c))
            .then(|| at..text.len() - rest.len())
    })
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether a `@` after `before` starts a word. `name@example.org` is an
/// address, not a mention of Example.
fn opens_mention(before: &str) -> bool {
    before.is_empty() || before.ends_with(char::is_whitespace)
}

/// `text` without `head`, compared letter by letter whatever the case; `None`
/// when `text` does not begin with `head`.
fn strip_ignore_case<'a>(text: &'a str, head: &str) -> Option<&'a str> {
    let mut rest = text;
    for expected in head.chars() {
        let found = rest.chars().next()?;
        if !found.to_lowercase().eq(expected.to_lowercase()) {
            return None;
        }
        rest = &rest[found.len_utf8()..];
    }
    Some(rest)
}

fn starts_with(text: &str, head: &str) -> bool {
    strip_ignore_case(text, head).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(id: &str, full_name: &str) -> Member {
        Member {
            id: id.into(),
            name: full_name.split_whitespace().next().unwrap().into(),
            full_name: full_name.into(),
            title: String::new(),
            email: String::new(),
            presence: crate::model::Presence::Active,
            color: 0,
            utc_offset: 0,
        }
    }

    fn members() -> Vec<Member> {
        vec![
            member("lena", "Lena Mironova"),
            member("timur", "Timur Aliyev"),
            member("tim", "Tim Cook"),
        ]
    }

    #[test]
    fn a_mention_is_being_typed_while_the_text_ends_in_one() {
        let query = |before, typed| Some(Query { before, typed });
        assert_eq!(super::query("Hi @"), query("Hi ", ""));
        assert_eq!(super::query("Hi @LE"), query("Hi ", "LE"));
        assert_eq!(super::query("@Лена"), query("", "Лена"));
        // Nothing follows the `@` yet but a name can: the text has to end with it.
        assert_eq!(super::query("@lena "), None);
        assert_eq!(super::query("@lena, hi"), None);
    }

    #[test]
    fn an_address_is_not_a_mention() {
        assert_eq!(query("mail@example.org"), None);
        assert_eq!(query("hi@lena"), None);
    }

    #[test]
    fn suggestions_narrow_with_what_is_typed() {
        let members = members();
        let names = |typed: &str| {
            suggestions(&members, typed)
                .into_iter()
                .map(|member| member.id.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(""), ["lena", "timur", "tim"]);
        assert_eq!(names("le"), ["lena"]);
        assert_eq!(names("LE"), ["lena"]);
        // The start of a full name narrows the same way.
        assert_eq!(names("lena m"), ["lena"]);
        assert_eq!(names("z"), Vec::<String>::new());
    }

    #[test]
    fn a_taken_suggestion_ends_in_a_space_with_the_cursor_after_it() {
        let completion = complete("Hi @le", "Lena");
        assert_eq!(completion.text, "Hi @Lena ");
        assert_eq!(completion.caret, completion.text.len());

        let untouched = complete("Hi", "Lena");
        assert_eq!((untouched.text.as_str(), untouched.caret), ("Hi", 2));
    }

    #[test]
    fn a_mention_is_a_whole_word_whatever_the_case() {
        let found = |text: &str, name: &str| ranges(text, name).collect::<Vec<_>>();
        let text = "@lena hi @Lena, @lena! @timur";
        assert_eq!(found(text, "lena"), [0..5, 9..14, 16..21]);
        assert_eq!(found(text, "Lena"), [0..5, 9..14, 16..21]);
        // `@tim` is not Timur, `@timur` is.
        assert_eq!(found(text, "tim"), []);
        let whole = 23..29;
        assert_eq!(found(text, "timur"), [whole]);
        // Letters of any script are compared in that script.
        assert_eq!(found("@Лена hi @лена", "лена"), [0..9, 13..22]);
    }

    #[test]
    fn an_at_inside_a_word_addresses_nobody() {
        assert_eq!(ranges("mail@lena hi x@lena", "lena").count(), 0);
        assert_eq!(ranges("@lena_x", "lena").count(), 0);
    }
}
