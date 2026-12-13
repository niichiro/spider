//! Where the UI is and what it does there: the chat it shows and the thread
//! beside it, the places it reads, who is typing in them and whether the
//! member is. The core needs it to know what to tell the UI and the server,
//! and when.

use std::{collections::HashMap, time::Duration};

use tokio::time::Instant;

/// How long what the UI shows may sit still before it counts as read.
pub(super) const READ_DEBOUNCE: Duration = Duration::from_millis(300);
/// How often the member tells the others they are still typing.
pub(super) const TYPING_HEARTBEAT: Duration = Duration::from_secs(4);
/// How long after the last keystroke the member stops typing, whatever the
/// UI says: two heartbeats without a key.
const TYPING_IDLE: Duration = TYPING_HEARTBEAT.saturating_mul(2);

/// A place where things happen and are read: a chat, or a thread of it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub conversation_id: String,
    pub thread_root_id: Option<String>,
}

/// The chat the UI shows, with the thread beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub conversation_id: String,
    pub thread_root_id: Option<String>,
}

impl Open {
    /// The chat itself.
    pub fn chat(&self) -> Place {
        self.place(None).expect("the chat is always a place")
    }

    /// The thread shown beside the chat, if one is.
    pub fn thread(&self) -> Option<Place> {
        self.thread_root_id.as_ref().map(|root| Place {
            conversation_id: self.conversation_id.clone(),
            thread_root_id: Some(root.clone()),
        })
    }

    /// The chat, or the thread shown beside it; `None` for a thread that is
    /// not shown.
    pub fn place(&self, thread_root_id: Option<String>) -> Option<Place> {
        let thread_root_id = match thread_root_id {
            None => None,
            Some(root) if Some(&root) == self.thread_root_id.as_ref() => Some(root),
            Some(_) => return None,
        };
        Some(Place {
            conversation_id: self.conversation_id.clone(),
            thread_root_id,
        })
    }
}

/// Whether the member is typing: where, when they last hit a key, when the
/// others were last told of it, and whether that went through.
struct Mine {
    at: Place,
    keystroke: Instant,
    last_tried: Instant,
    told: bool,
}

/// What a keystroke has the core tell the others.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Told {
    /// Nothing new: they were told already, and are told again on time.
    Nothing,
    /// That the member types in `at`; and, if they typed somewhere else
    /// before, that they stopped there.
    Started { stopped: Option<Place>, at: Place },
}

/// What the member's typing needs from one moment to the next.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Typing {
    /// To be told again.
    Still(Place),
    /// To be taken back.
    Stopped(Place),
}

/// Whether the place is one of those `open` shows: its chat, or its thread.
fn shown(open: &Option<Open>, place: &Place) -> bool {
    open.as_ref().is_some_and(|open| {
        place == &open.chat() || open.thread().is_some_and(|thread| thread == *place)
    })
}

#[derive(Default)]
pub struct View {
    /// The chat the UI shows, with the thread beside it.
    pub open: Option<Open>,
    /// Where the UI reads. Each with the moment its next mark falls due, or
    /// `None` while nothing new came to mark.
    reading: Vec<(Place, Option<Instant>)>,
    /// Who is typing in a place, in the order they started, and until when.
    typing: HashMap<Place, Vec<(String, Instant)>>,
    mine: Option<Mine>,
}

impl View {
    /// The UI went over to `open`: another chat, or another thread beside
    /// it. What is no longer shown is not read, and the composer is another
    /// one, so the member types nowhere. Gives where the others were told
    /// they typed, to be told they stopped.
    pub fn moved_to(&mut self, open: Open) -> Option<Place> {
        self.open = Some(open);
        self.stop_reading_elsewhere();
        self.left_typing()
    }

    /// The UI closed the thread; [`Self::moved_to`] says what that means.
    pub fn thread_closed(&mut self) -> Option<Place> {
        if let Some(open) = &mut self.open {
            open.thread_root_id = None;
        }
        self.stop_reading_elsewhere();
        self.left_typing()
    }

    fn stop_reading_elsewhere(&mut self) {
        let open = &self.open;
        self.reading.retain(|(place, _)| shown(open, place));
    }

    /// The place of the open chat, or of the thread shown beside it.
    pub fn place(&self, thread_root_id: Option<String>) -> Option<Place> {
        self.open.as_ref()?.place(thread_root_id)
    }

    // ---- reading ----

    /// Whether the UI reads the place: it shows the end of what is there.
    pub fn reading(&mut self, place: Place, reading: bool, now: Instant) {
        if reading {
            if !self.reading.iter().any(|(at, _)| at == &place) {
                self.reading.push((place, Some(now + READ_DEBOUNCE)));
            }
        } else {
            self.reading.retain(|(at, _)| at != &place);
        }
    }

    /// Something new came into the place: it is marked read a moment later,
    /// if the UI is reading there.
    pub fn something_new(&mut self, place: &Place, now: Instant) {
        if let Some((_, due)) = self.reading.iter_mut().find(|(at, _)| at == place) {
            *due = due.or(Some(now + READ_DEBOUNCE));
        }
    }

    /// Every place the UI reads is marked again, the next moment the core
    /// looks: for after the server was away.
    pub fn mark_all(&mut self, now: Instant) {
        for (_, due) in &mut self.reading {
            *due = Some(now);
        }
    }

    /// The places whose mark falls due now. They stay read, with nothing due
    /// until something new comes.
    pub fn marks_due(&mut self, now: Instant) -> Vec<Place> {
        let due = self
            .reading
            .iter()
            .filter(|(_, due)| due.is_some_and(|at| at <= now))
            .map(|(place, _)| place.clone())
            .collect();
        for (_, due) in &mut self.reading {
            if due.is_some_and(|at| at <= now) {
                *due = None;
            }
        }
        due
    }

    /// When the first of the marks falls due.
    pub fn next_mark(&self) -> Option<Instant> {
        self.reading.iter().filter_map(|(_, due)| *due).min()
    }

    // ---- who else is typing ----

    /// Somebody is typing in the place until `until`.
    pub fn typing_came(&mut self, place: Place, member: String, until: Instant) {
        let typing = self.typing.entry(place).or_default();
        match typing.iter_mut().find(|(who, _)| *who == member) {
            Some(known) => known.1 = until,
            None => typing.push((member, until)),
        }
    }

    /// Takes whoever stopped typing out; tells whether anybody did.
    pub fn typing_went_out(&mut self, now: Instant) -> bool {
        let mut went_out = false;
        for typing in self.typing.values_mut() {
            let before = typing.len();
            typing.retain(|(_, until)| *until > now);
            went_out |= typing.len() != before;
        }
        self.typing.retain(|_, typing| !typing.is_empty());
        went_out
    }

    /// Who is typing in the place now, in the order they started.
    pub fn typing_in(&self, place: &Place, now: Instant) -> Vec<String> {
        self.typing
            .get(place)
            .into_iter()
            .flatten()
            .filter(|(_, until)| *until > now)
            .map(|(member, _)| member.clone())
            .collect()
    }

    /// When the first of the typing indicators goes out.
    pub fn next_typing_out(&self) -> Option<Instant> {
        self.typing
            .values()
            .flatten()
            .map(|(_, until)| *until)
            .min()
    }

    // ---- the member's own typing ----

    /// The member hit a key in the place.
    pub fn keystroke(&mut self, at: Place, now: Instant) -> Told {
        if let Some(mine) = self.mine.as_mut().filter(|mine| mine.at == at) {
            mine.keystroke = now;
            return Told::Nothing;
        }
        let stopped = self.left_typing();
        self.mine = Some(Mine {
            at: at.clone(),
            keystroke: now,
            last_tried: now,
            told: true,
        });
        Told::Started { stopped, at }
    }

    /// The UI says the member stopped typing in the place; gives where the
    /// others were told they typed, to be told they stopped.
    pub fn typing_stopped(&mut self, at: &Place) -> Option<Place> {
        self.mine
            .as_ref()
            .is_some_and(|mine| mine.at == *at)
            .then(|| self.left_typing())
            .flatten()
    }

    /// The member types nowhere any more; gives where the others were told
    /// they typed, to be told they stopped.
    pub fn left_typing(&mut self) -> Option<Place> {
        let told = self
            .mine
            .as_ref()
            .filter(|mine| mine.told)
            .map(|mine| mine.at.clone());
        self.mine = None;
        told
    }

    /// The others could not be told this time: the next beat tells them,
    /// or the stream coming back.
    pub fn typing_untold(&mut self) {
        if let Some(mine) = &mut self.mine {
            mine.told = false;
        }
    }

    /// What the member's typing needs now: to be told again, or taken back.
    pub fn typing_tick(&mut self, now: Instant) -> Option<Typing> {
        let mine = self.mine.as_mut()?;
        // Two heartbeats without a key: the member stopped typing, whatever
        // the UI said.
        if now >= mine.keystroke + TYPING_IDLE {
            // Whoever was not told they typed is not told they stopped.
            let stopped = mine.told.then(|| Typing::Stopped(mine.at.clone()));
            self.mine = None;
            return stopped;
        }
        // Told before: said again at the next beat. Not told: now.
        if mine.told && now < mine.last_tried + TYPING_HEARTBEAT {
            return None;
        }
        mine.last_tried = now;
        mine.told = true;
        Some(Typing::Still(mine.at.clone()))
    }

    /// When the member's typing is next looked at.
    pub fn next_keystroke_check(&self) -> Option<Instant> {
        self.mine.as_ref().map(|mine| {
            // A beat after the last try, told or not: nothing is tried at
            // once, and again at once. The stream coming back tells sooner.
            (mine.last_tried + TYPING_HEARTBEAT).min(mine.keystroke + TYPING_IDLE)
        })
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::{Duration, Instant};

    use super::{Open, READ_DEBOUNCE, TYPING_HEARTBEAT, Told, Typing, View};

    fn general() -> Open {
        Open {
            conversation_id: "general".into(),
            thread_root_id: None,
        }
    }

    fn thread(root: &str) -> Open {
        Open {
            thread_root_id: Some(root.into()),
            ..general()
        }
    }

    #[test]
    fn only_a_thread_that_is_shown_is_a_thread_to_speak_of() {
        assert_eq!(general().thread(), None);
        assert_eq!(
            thread("m1").thread(),
            Some(super::Place {
                conversation_id: "general".into(),
                thread_root_id: Some("m1".into()),
            })
        );
    }

    #[tokio::test(start_paused = true)]
    async fn what_is_read_is_marked_once_it_sat_still_for_a_moment() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.reading(place.clone(), true, now);
        assert_eq!(view.next_mark(), Some(now + READ_DEBOUNCE));
        // Not yet.
        assert!(view.marks_due(now).is_empty());

        tokio::time::advance(READ_DEBOUNCE).await;
        assert_eq!(view.marks_due(Instant::now()), std::slice::from_ref(&place));
        // Marked, and nothing due until something new comes.
        assert_eq!(view.next_mark(), None);
        assert!(view.marks_due(Instant::now()).is_empty());

        view.something_new(&place, Instant::now());
        assert_eq!(view.next_mark(), Some(Instant::now() + READ_DEBOUNCE));
        // What comes while a mark is due does not push it back.
        tokio::time::advance(READ_DEBOUNCE / 2).await;
        view.something_new(&place, Instant::now());
        assert_eq!(view.next_mark(), Some(now + 2 * READ_DEBOUNCE));
    }

    #[tokio::test(start_paused = true)]
    async fn what_came_into_a_place_nobody_reads_is_not_marked() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.something_new(&place, now);
        assert_eq!(view.next_mark(), None);

        view.reading(place.clone(), true, now);
        view.reading(place.clone(), false, now);
        assert_eq!(view.next_mark(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn moving_on_takes_the_reader_away_from_what_is_no_longer_shown() {
        let now = Instant::now();
        let mut view = View::default();
        view.moved_to(thread("m1"));
        let (chat, replies) = (general().chat(), thread("m1").thread().expect("the thread"));
        view.reading(chat.clone(), true, now);
        view.reading(replies.clone(), true, now);

        // The thread closed: the chat is still read, the thread is not.
        assert_eq!(view.thread_closed(), None);
        assert_eq!(view.next_mark(), Some(now + READ_DEBOUNCE));
        view.moved_to(general());
        view.reading(chat.clone(), true, now);
        view.moved_to(Open {
            conversation_id: "random".into(),
            thread_root_id: None,
        });
        assert_eq!(view.next_mark(), None);

        // A thread that is not shown is no place the UI can read or type in.
        assert_eq!(view.place(Some("m9".into())), None);
        assert_eq!(
            view.place(None).map(|place| place.conversation_id),
            Some("random".into())
        );
    }

    #[tokio::test(start_paused = true)]
    async fn every_mark_falls_due_when_the_server_is_back() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.moved_to(general());
        view.reading(place.clone(), true, now);
        assert_eq!(
            view.marks_due(now + READ_DEBOUNCE),
            std::slice::from_ref(&place)
        );

        view.mark_all(now + 2 * READ_DEBOUNCE);
        assert_eq!(view.marks_due(now + 2 * READ_DEBOUNCE), [place]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_typing_indicator_lives_as_long_as_the_server_said() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.typing_came(place.clone(), "lena".into(), now + Duration::from_secs(6));
        view.typing_came(place.clone(), "timur".into(), now + Duration::from_secs(3));
        assert_eq!(view.typing_in(&place, now), ["lena", "timur"]);

        assert!(!view.typing_went_out(now + Duration::from_secs(2)));
        assert!(view.typing_went_out(now + Duration::from_secs(4)));
        assert_eq!(
            view.typing_in(&place, now + Duration::from_secs(4)),
            ["lena"]
        );
        assert!(view.typing_went_out(now + Duration::from_secs(7)));
        assert!(
            view.typing_in(&place, now + Duration::from_secs(7))
                .is_empty()
        );
        // Nobody went the second time.
        assert!(!view.typing_went_out(now + Duration::from_secs(8)));
    }

    #[tokio::test(start_paused = true)]
    async fn my_typing_is_told_once_and_then_again_every_heartbeat() {
        let now = Instant::now();
        let mut view = View::default();
        let (general, random) = (
            Open {
                conversation_id: "general".into(),
                thread_root_id: None,
            },
            Open {
                conversation_id: "random".into(),
                thread_root_id: None,
            },
        );
        assert_eq!(
            view.keystroke(general.chat(), now),
            Told::Started {
                stopped: None,
                at: general.chat()
            }
        );
        // Another key in the same place tells nothing new.
        assert_eq!(view.keystroke(general.chat(), now), Told::Nothing);

        tokio::time::advance(TYPING_HEARTBEAT).await;
        let later = Instant::now();
        assert_eq!(view.typing_tick(later), Some(Typing::Still(general.chat())));
        assert_eq!(view.typing_tick(later), None);

        // Typing somewhere else stops it here.
        assert_eq!(
            view.keystroke(random.chat(), later),
            Told::Started {
                stopped: Some(general.chat()),
                at: random.chat()
            }
        );
        assert_eq!(view.typing_stopped(&random.chat()), Some(random.chat()));
        assert_eq!(view.typing_tick(later), None);
    }

    #[tokio::test(start_paused = true)]
    async fn my_typing_stops_by_itself_two_heartbeats_after_the_last_key() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.keystroke(place.clone(), now);
        let idle = 2 * TYPING_HEARTBEAT;

        assert_eq!(
            view.typing_tick(now + idle - Duration::from_millis(1)),
            Some(Typing::Still(place.clone()))
        );
        assert_eq!(
            view.typing_tick(now + idle),
            Some(Typing::Stopped(place.clone()))
        );
        assert_eq!(view.typing_tick(now + idle), None);
    }

    #[tokio::test(start_paused = true)]
    async fn typing_the_others_were_not_told_of_is_not_taken_back_from_them() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.keystroke(place.clone(), now);
        view.typing_untold();
        // The next moment tells them, and goes on telling.
        assert_eq!(view.typing_tick(now), Some(Typing::Still(place.clone())));

        view.typing_untold();
        // Never told, never taken back: it just ends.
        assert_eq!(view.typing_tick(now + 2 * TYPING_HEARTBEAT), None);
    }

    #[tokio::test(start_paused = true)]
    async fn typing_that_could_not_be_told_is_tried_again_a_beat_later_not_at_once() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.keystroke(place.clone(), now);
        assert_eq!(view.next_keystroke_check(), Some(now + TYPING_HEARTBEAT));

        // The server was not reached: the core is not woken at once to try
        // again, but a beat after the try.
        view.typing_untold();
        assert_eq!(view.next_keystroke_check(), Some(now + TYPING_HEARTBEAT));
        let again = now + Duration::from_millis(500);
        view.typing_tick(again);
        view.typing_untold();
        assert_eq!(view.next_keystroke_check(), Some(again + TYPING_HEARTBEAT));
        // The typing ends two beats after the last key, tried or not.
        assert_eq!(view.typing_tick(now + 2 * TYPING_HEARTBEAT), None);
    }
}
