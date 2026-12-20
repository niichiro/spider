use std::{collections::HashMap, time::Duration};

use tokio::time::Instant;

/// How long what the UI shows may sit still before it counts as read.
pub(crate) const READ_DEBOUNCE: Duration = Duration::from_millis(300);
pub(crate) const TYPING_HEARTBEAT: Duration = Duration::from_secs(4);
/// Two heartbeats without a key, whatever the UI says.
const TYPING_IDLE: Duration = TYPING_HEARTBEAT.saturating_mul(2);

/// Where things happen and are read: a chat, or a thread of it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ChatOrThread {
    pub conversation_id: String,
    pub thread_root_id: Option<String>,
}

/// The chat the UI shows, with the thread beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub conversation_id: String,
    pub thread_root_id: Option<String>,
}

impl Shown {
    pub fn chat(&self) -> ChatOrThread {
        self.place(None).expect("the chat is always a place")
    }

    pub fn thread(&self) -> Option<ChatOrThread> {
        self.thread_root_id.as_ref().map(|root| ChatOrThread {
            conversation_id: self.conversation_id.clone(),
            thread_root_id: Some(root.clone()),
        })
    }

    /// `None` for a thread that is not shown.
    pub fn place(&self, thread_root_id: Option<String>) -> Option<ChatOrThread> {
        let thread_root_id = match thread_root_id {
            None => None,
            Some(root) if Some(&root) == self.thread_root_id.as_ref() => Some(root),
            Some(_) => return None,
        };
        Some(ChatOrThread {
            conversation_id: self.conversation_id.clone(),
            thread_root_id,
        })
    }
}

/// The member's own typing: where, when the last key was, when the others were last told, and whether at all.
struct MyTyping {
    place: ChatOrThread,
    last_key_at: Instant,
    last_told_at: Instant,
    told_server: bool,
}

/// What a keystroke has the core tell the others.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TypingToTell {
    /// Nothing new: they were told already, and are told again on time.
    Nothing,
    /// That the member types in `at`, and stopped in `stopped` if they did.
    Started {
        stopped: Option<ChatOrThread>,
        at: ChatOrThread,
    },
}

/// What the member's typing needs from one moment to the next.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TypingDue {
    /// To be told again.
    Still(ChatOrThread),
    /// To be taken back.
    Stopped(ChatOrThread),
}

fn is_shown(open: &Option<Shown>, place: &ChatOrThread) -> bool {
    open.as_ref().is_some_and(|open| {
        place == &open.chat() || open.thread().is_some_and(|thread| thread == *place)
    })
}

/// Where the UI reads, and when its next mark falls due (`None`: nothing to mark).
struct Reading {
    place: ChatOrThread,
    mark_due: Option<Instant>,
}

#[derive(Default)]
pub struct View {
    pub open: Option<Shown>,
    /// A direct chat asked for and not named by the server yet.
    opening_direct: Option<String>,
    /// Where the UI reads.
    reading: Vec<Reading>,
    /// Who is typing in a place, by id, in the order they started, and until when.
    typing: HashMap<ChatOrThread, Vec<(String, Instant)>>,
    my_typing: Option<MyTyping>,
}

impl View {
    /// The member asked for a direct chat: it is opened once the server names it, unless they move first.
    pub fn wants_direct(&mut self, partner_id: String) {
        self.opening_direct = Some(partner_id);
    }

    /// The server named a direct chat: whether it is the one the member still waits for. The wait ends either way.
    pub fn direct_came(&mut self, partner_id: Option<&str>) -> bool {
        self.opening_direct
            .take()
            .is_some_and(|waited_for| Some(waited_for.as_str()) == partner_id)
    }

    /// The server would not name the direct chat: nothing is waited for any more.
    pub fn direct_refused(&mut self) {
        self.opening_direct = None;
    }

    /// Gives where the others were told the member typed, to be told they stopped.
    pub fn moved_to(&mut self, open: Shown) -> Option<ChatOrThread> {
        self.open = Some(open);
        self.opening_direct = None;
        self.stop_reading_elsewhere();
        self.stop_typing()
    }

    /// The UI closed the thread; [`Self::moved_to`] says what that means.
    pub fn thread_closed(&mut self) -> Option<ChatOrThread> {
        if let Some(open) = &mut self.open {
            open.thread_root_id = None;
        }
        self.opening_direct = None;
        self.stop_reading_elsewhere();
        self.stop_typing()
    }

    fn stop_reading_elsewhere(&mut self) {
        let open = &self.open;
        self.reading.retain(|at| is_shown(open, &at.place));
    }

    pub fn place(&self, thread_root_id: Option<String>) -> Option<ChatOrThread> {
        self.open.as_ref()?.place(thread_root_id)
    }

    /// Whether the UI reads the place: it shows the end of what is there.
    pub fn reading(&mut self, place: ChatOrThread, reading: bool, now: Instant) {
        if reading {
            if !self.reading.iter().any(|at| at.place == place) {
                self.reading.push(Reading {
                    place,
                    mark_due: Some(now + READ_DEBOUNCE),
                });
            }
        } else {
            self.reading.retain(|at| at.place != place);
        }
    }

    /// Marked read a moment later, if the UI is reading there.
    pub fn message_arrived(&mut self, place: &ChatOrThread, now: Instant) {
        if let Some(at) = self.reading.iter_mut().find(|at| &at.place == place) {
            at.mark_due = at.mark_due.or(Some(now + READ_DEBOUNCE));
        }
    }

    /// For after the server was away: every place the UI reads is marked again.
    pub fn mark_all(&mut self, now: Instant) {
        for at in &mut self.reading {
            at.mark_due = Some(now);
        }
    }

    /// Nothing stays due until something new comes.
    pub fn marks_due(&mut self, now: Instant) -> Vec<ChatOrThread> {
        let due = self
            .reading
            .iter()
            .filter(|at| at.mark_due.is_some_and(|moment| moment <= now))
            .map(|at| at.place.clone())
            .collect();
        for at in &mut self.reading {
            if at.mark_due.is_some_and(|moment| moment <= now) {
                at.mark_due = None;
            }
        }
        due
    }

    pub fn next_mark(&self) -> Option<Instant> {
        self.reading.iter().filter_map(|at| at.mark_due).min()
    }

    pub fn typing_came(&mut self, place: ChatOrThread, member: String, until: Instant) {
        let typing = self.typing.entry(place).or_default();
        match typing.iter_mut().find(|(who, _)| *who == member) {
            Some(known) => known.1 = until,
            None => typing.push((member, until)),
        }
    }

    /// Tells whether anybody did.
    pub fn drop_expired_typing(&mut self, now: Instant) -> bool {
        let mut went_out = false;
        for typing in self.typing.values_mut() {
            let before = typing.len();
            typing.retain(|(_, until)| *until > now);
            went_out |= typing.len() != before;
        }
        self.typing.retain(|_, typing| !typing.is_empty());
        went_out
    }

    /// Who is typing in the place now, by id, in the order they started.
    pub fn typing_in(&self, place: &ChatOrThread, now: Instant) -> Vec<String> {
        self.typing
            .get(place)
            .into_iter()
            .flatten()
            .filter(|(_, until)| *until > now)
            .map(|(who, _)| who.clone())
            .collect()
    }

    pub fn next_typing_out(&self) -> Option<Instant> {
        self.typing
            .values()
            .flatten()
            .map(|(_, until)| *until)
            .min()
    }

    pub fn keystroke(&mut self, at: ChatOrThread, now: Instant) -> TypingToTell {
        if let Some(mine) = self.my_typing.as_mut().filter(|mine| mine.place == at) {
            mine.last_key_at = now;
            return TypingToTell::Nothing;
        }
        let stopped = self.stop_typing();
        self.my_typing = Some(MyTyping {
            place: at.clone(),
            last_key_at: now,
            last_told_at: now,
            told_server: true,
        });
        TypingToTell::Started { stopped, at }
    }

    /// Gives where the others were told they typed, to be told they stopped.
    pub fn typing_stopped(&mut self, at: &ChatOrThread) -> Option<ChatOrThread> {
        self.my_typing
            .as_ref()
            .is_some_and(|mine| mine.place == *at)
            .then(|| self.stop_typing())
            .flatten()
    }

    /// The member types nowhere any more; gives the place to be told they stopped.
    pub fn stop_typing(&mut self) -> Option<ChatOrThread> {
        let told = self
            .my_typing
            .as_ref()
            .filter(|mine| mine.told_server)
            .map(|mine| mine.place.clone());
        self.my_typing = None;
        told
    }

    /// The others could not be told of typing there: the next beat tells them, or the stream coming back.
    pub fn typing_not_told_at(&mut self, place: &ChatOrThread) {
        if let Some(mine) = self.my_typing.as_mut().filter(|mine| mine.place == *place) {
            mine.told_server = false;
        }
    }

    pub fn typing_due(&mut self, now: Instant) -> Option<TypingDue> {
        let mine = self.my_typing.as_mut()?;
        // Two heartbeats without a key: the member stopped typing, whatever
        // the UI said.
        if now >= mine.last_key_at + TYPING_IDLE {
            // Whoever was not told they typed is not told they stopped.
            let stopped = mine
                .told_server
                .then(|| TypingDue::Stopped(mine.place.clone()));
            self.my_typing = None;
            return stopped;
        }
        // Told before: said again at the next beat. Not told: now.
        if mine.told_server && now < mine.last_told_at + TYPING_HEARTBEAT {
            return None;
        }
        mine.last_told_at = now;
        mine.told_server = true;
        Some(TypingDue::Still(mine.place.clone()))
    }

    pub fn next_keystroke_check(&self) -> Option<Instant> {
        self.my_typing.as_ref().map(|mine| {
            // A beat after the last try, told or not: nothing is tried at
            // once, and again at once. The stream coming back tells sooner.
            (mine.last_told_at + TYPING_HEARTBEAT).min(mine.last_key_at + TYPING_IDLE)
        })
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::{Duration, Instant};

    use super::{READ_DEBOUNCE, Shown, TYPING_HEARTBEAT, TypingDue, TypingToTell, View};

    fn general() -> Shown {
        Shown {
            conversation_id: "general".into(),
            thread_root_id: None,
        }
    }

    fn thread(root: &str) -> Shown {
        Shown {
            thread_root_id: Some(root.into()),
            ..general()
        }
    }

    fn who_types(typing: &[String]) -> Vec<&str> {
        typing.iter().map(String::as_str).collect()
    }

    #[test]
    fn a_direct_chat_asked_for_is_opened_once_the_server_names_it() {
        let mut view = View::default();
        view.wants_direct("lena".into());
        assert!(view.direct_came(Some("lena")));
        // The wait ended with it: told of again, it opens nothing.
        assert!(!view.direct_came(Some("lena")));
    }

    #[test]
    fn a_direct_chat_asked_for_is_no_longer_waited_for_once_the_member_moved() {
        let mut view = View::default();
        view.wants_direct("lena".into());
        view.moved_to(general());
        assert!(!view.direct_came(Some("lena")));
        view.wants_direct("lena".into());
        view.thread_closed();
        assert!(!view.direct_came(Some("lena")));
    }

    #[test]
    fn a_direct_chat_the_server_would_not_name_is_waited_for_no_longer() {
        let mut view = View::default();
        view.wants_direct("lena".into());
        view.direct_refused();
        assert!(!view.direct_came(Some("lena")));
    }

    #[test]
    fn only_a_thread_that_is_shown_is_a_thread_to_speak_of() {
        assert_eq!(general().thread(), None);
        assert_eq!(
            thread("m1").thread(),
            Some(super::ChatOrThread {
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
        assert!(view.marks_due(now).is_empty());

        tokio::time::advance(READ_DEBOUNCE).await;
        assert_eq!(view.marks_due(Instant::now()), std::slice::from_ref(&place));
        assert_eq!(view.next_mark(), None);
        assert!(view.marks_due(Instant::now()).is_empty());

        view.message_arrived(&place, Instant::now());
        assert_eq!(view.next_mark(), Some(Instant::now() + READ_DEBOUNCE));
        // What comes while a mark is due does not push it back.
        tokio::time::advance(READ_DEBOUNCE / 2).await;
        view.message_arrived(&place, Instant::now());
        assert_eq!(view.next_mark(), Some(now + 2 * READ_DEBOUNCE));
    }

    #[tokio::test(start_paused = true)]
    async fn what_came_into_a_place_nobody_reads_is_not_marked() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.message_arrived(&place, now);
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

        assert_eq!(view.thread_closed(), None);
        assert_eq!(view.next_mark(), Some(now + READ_DEBOUNCE));
        view.moved_to(general());
        view.reading(chat.clone(), true, now);
        view.moved_to(Shown {
            conversation_id: "random".into(),
            thread_root_id: None,
        });
        assert_eq!(view.next_mark(), None);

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
        view.typing_came(
            place.clone(),
            "lena".to_owned(),
            now + Duration::from_secs(6),
        );
        view.typing_came(
            place.clone(),
            "timur".to_owned(),
            now + Duration::from_secs(3),
        );
        assert_eq!(who_types(&view.typing_in(&place, now)), ["lena", "timur"]);

        assert!(!view.drop_expired_typing(now + Duration::from_secs(2)));
        assert!(view.drop_expired_typing(now + Duration::from_secs(4)));
        assert_eq!(
            who_types(&view.typing_in(&place, now + Duration::from_secs(4))),
            ["lena"]
        );
        assert!(view.drop_expired_typing(now + Duration::from_secs(7)));
        assert!(
            view.typing_in(&place, now + Duration::from_secs(7))
                .is_empty()
        );
        assert!(!view.drop_expired_typing(now + Duration::from_secs(8)));
    }

    #[tokio::test(start_paused = true)]
    async fn my_typing_is_told_once_and_then_again_every_heartbeat() {
        let now = Instant::now();
        let mut view = View::default();
        let (general, random) = (
            Shown {
                conversation_id: "general".into(),
                thread_root_id: None,
            },
            Shown {
                conversation_id: "random".into(),
                thread_root_id: None,
            },
        );
        assert_eq!(
            view.keystroke(general.chat(), now),
            TypingToTell::Started {
                stopped: None,
                at: general.chat()
            }
        );
        assert_eq!(view.keystroke(general.chat(), now), TypingToTell::Nothing);

        tokio::time::advance(TYPING_HEARTBEAT).await;
        let later = Instant::now();
        assert_eq!(
            view.typing_due(later),
            Some(TypingDue::Still(general.chat()))
        );
        assert_eq!(view.typing_due(later), None);

        // Typing somewhere else stops it here.
        assert_eq!(
            view.keystroke(random.chat(), later),
            TypingToTell::Started {
                stopped: Some(general.chat()),
                at: random.chat()
            }
        );
        assert_eq!(view.typing_stopped(&random.chat()), Some(random.chat()));
        assert_eq!(view.typing_due(later), None);
    }

    #[tokio::test(start_paused = true)]
    async fn my_typing_stops_by_itself_two_heartbeats_after_the_last_key() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.keystroke(place.clone(), now);
        let idle = 2 * TYPING_HEARTBEAT;

        assert_eq!(
            view.typing_due(now + idle - Duration::from_millis(1)),
            Some(TypingDue::Still(place.clone()))
        );
        assert_eq!(
            view.typing_due(now + idle),
            Some(TypingDue::Stopped(place.clone()))
        );
        assert_eq!(view.typing_due(now + idle), None);
    }

    #[tokio::test(start_paused = true)]
    async fn typing_the_others_were_not_told_of_is_not_taken_back_from_them() {
        let now = Instant::now();
        let mut view = View::default();
        let place = general().chat();
        view.keystroke(place.clone(), now);
        view.typing_not_told_at(&place);
        assert_eq!(view.typing_due(now), Some(TypingDue::Still(place.clone())));

        view.typing_not_told_at(&place);
        // Never told, never taken back: it just ends.
        assert_eq!(view.typing_due(now + 2 * TYPING_HEARTBEAT), None);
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
        view.typing_not_told_at(&place);
        assert_eq!(view.next_keystroke_check(), Some(now + TYPING_HEARTBEAT));
        let again = now + Duration::from_millis(500);
        view.typing_due(again);
        view.typing_not_told_at(&place);
        assert_eq!(view.next_keystroke_check(), Some(again + TYPING_HEARTBEAT));
        // The typing ends two beats after the last key, tried or not.
        assert_eq!(view.typing_due(now + 2 * TYPING_HEARTBEAT), None);
    }
}
