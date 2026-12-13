//! The `@name` syntax: where a message addresses a member, how a name that
//! is being typed is completed, and how an address becomes the token the
//! text is sent with.

use std::{collections::HashMap, ops::Range};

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

/// How the text that is sent addresses a member: their id in a `<@…>`.
const TOKEN_OPEN: &str = "<@";

/// In place of the name of a member who is not known, or no more.
const UNKNOWN: &str = "unknown";

/// What a message says once the members it addresses have their names back.
#[derive(Debug, Default, PartialEq)]
pub struct Shown {
    pub text: String,
    /// Where in `text` the names of addressed members are, `@` included.
    pub names: Vec<Range<usize>>,
}

/// `text` as it is sent: every `@` that addresses one of `members` by name
/// becomes their token, so that everybody reading it knows who is meant.
pub fn tokenized(text: &str, members: &HashMap<String, Member>) -> String {
    let mut found: Vec<(Range<usize>, &str)> = members
        .values()
        .flat_map(|member| {
            [&member.name, &member.full_name]
                .into_iter()
                .flat_map(move |name| {
                    ranges(text, name).map(move |span| (span, member.id.as_str()))
                })
        })
        .collect();
    // Of two mentions starting in the same place the longer one is meant.
    found.sort_unstable_by_key(|(span, _)| (span.start, std::cmp::Reverse(span.end)));
    let code = code_spans(text);
    let mut sent = String::with_capacity(text.len());
    let mut at = 0;
    for (span, id) in found {
        let in_code = code
            .iter()
            .any(|code| code.start <= span.start && span.start < code.end);
        if span.start < at || in_code {
            continue;
        }
        sent.push_str(&text[at..span.start]);
        sent.push_str(TOKEN_OPEN);
        sent.push_str(id);
        sent.push('>');
        at = span.end;
    }
    sent.push_str(&text[at..]);
    sent
}

/// The text of a message as it is read: each token is the name of the member
/// it stands for.
pub fn shown(text: &str, members: &HashMap<String, Member>) -> Shown {
    let mut shown = Shown::default();
    let mut rest = text;
    while let Some(open) = rest.find(TOKEN_OPEN) {
        shown.text.push_str(&rest[..open]);
        let after = &rest[open + TOKEN_OPEN.len()..];
        let Some(close) = after.find('>') else {
            // No token after all: shown as it was typed.
            shown.text.push_str(&rest[open..]);
            return shown;
        };
        let name = members
            .get(&after[..close])
            .map_or(UNKNOWN, |member| member.name.as_str());
        let start = shown.text.len();
        shown.text.push('@');
        shown.text.push_str(name);
        shown.names.push(start..shown.text.len());
        rest = &after[close + 1..];
    }
    shown.text.push_str(rest);
    shown
}

/// The spans of `text` between two runs of the same number of backticks.
pub(crate) fn code_spans(text: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut offset = 0;
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let ticks = rest[open..]
            .bytes()
            .take_while(|byte| *byte == b'`')
            .count();
        let closing = "`".repeat(ticks);
        let body = &rest[open + ticks..];
        // A run longer than the opening one does not close the span.
        let end = body
            .match_indices(closing.as_str())
            .find(|(at, _)| !body[at + ticks..].starts_with('`'))
            .map(|(at, _)| open + ticks + at + ticks);
        let Some(end) = end else {
            break;
        };
        spans.push(offset + open..offset + end);
        rest = &rest[end..];
        offset += end;
    }
    spans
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

    fn directory() -> HashMap<String, Member> {
        members()
            .into_iter()
            .map(|member| (member.id.clone(), member))
            .collect()
    }

    #[test]
    fn an_address_goes_out_as_the_token_of_who_it_addresses() {
        let members = directory();
        assert_eq!(
            tokenized("Thanks @lena and @LENA, @tim", &members),
            "Thanks <@lena> and <@lena>, <@tim>",
        );
        // A full name addresses as well as a short one, and wins where both do.
        assert_eq!(tokenized("@lena mironova", &members), "<@lena>");
        // What sits between backticks is sent as it was typed.
        assert_eq!(tokenized("`@lena` @lena", &members), "`@lena` <@lena>");
        // An address is not an address of Lena.
        assert_eq!(tokenized("mail@lena", &members), "mail@lena");
        assert_eq!(
            tokenized("Nothing to address", &members),
            "Nothing to address"
        );
    }

    #[test]
    fn a_token_is_shown_as_the_name_of_who_it_stands_for() {
        let members = directory();
        let text = shown("Thanks <@lena> and <@timur>!", &members);
        assert_eq!(text.text, "Thanks @Lena and @Timur!");
        assert_eq!(text.names, [7..12, 17..23]);
    }

    #[test]
    fn what_is_no_token_is_shown_as_it_came() {
        let members = directory();
        // Somebody who is not known any more, a token that never closes.
        let text = shown("<@nobody> wrote <@lena", &members);
        assert_eq!(text.text, "@unknown wrote <@lena");
        assert_eq!(text.names, std::iter::once(0..8).collect::<Vec<_>>());
    }
}
