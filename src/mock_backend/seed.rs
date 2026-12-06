//! Seed data of the mock backend: who is around, what chats exist and what
//! was said in them.

use std::collections::HashMap;

use crate::model::{ConversationKind, Member, Message, Presence, Reaction, Timestamp, Workspace};

use super::Chat;

pub(super) const MAIN: &str = "artek-2026";
pub(super) const LOUNGE: &str = "artek-lounge";

const EVERYONE: &[&str] = &[
    "pavel", "lena", "timur", "marina", "denis", "olga", "ilya", "sasha", "katya",
];
const LOUNGE_MEMBERS: &[&str] = &["lena", "timur", "olga", "katya"];

/// The account the seeded flags and counters belong to.
pub(super) const PAVEL: &str = "pavel";

pub(super) fn workspaces() -> Vec<Workspace> {
    vec![workspace(MAIN, EVERYONE), workspace(LOUNGE, LOUNGE_MEMBERS)]
}

pub(super) fn members() -> Vec<Member> {
    vec![
        member(
            "pavel",
            "Pavel Sorokin",
            "Frontend Engineer",
            Presence::Active,
            0x4ec0d4,
            3,
        ),
        member(
            "lena",
            "Lena Mironova",
            "Product Designer",
            Presence::Active,
            0xe8a33d,
            3,
        ),
        member(
            "timur",
            "Timur Aliyev",
            "Backend Engineer",
            Presence::Away,
            0x7c3085,
            5,
        ),
        member(
            "marina",
            "Marina Volkova",
            "Program Director",
            Presence::Active,
            0x3eb991,
            3,
        ),
        member(
            "denis",
            "Denis Orlov",
            "Camp Coordinator",
            Presence::Offline,
            0x36c5f0,
            3,
        ),
        member(
            "olga",
            "Olga Belova",
            "Media Producer",
            Presence::Active,
            0xe01e5a,
            2,
        ),
        member(
            "ilya",
            "Ilya Kuznetsov",
            "Backend Engineer",
            Presence::Away,
            0x2b689c,
            3,
        ),
        member(
            "sasha",
            "Sasha Gurin",
            "QA Engineer",
            Presence::Offline,
            0xecb22e,
            3,
        ),
        member(
            "katya",
            "Katya Fadeeva",
            "Illustrator",
            Presence::Active,
            0xbe6034,
            7,
        ),
    ]
}

pub(super) fn chats() -> Vec<Chat> {
    let mut chats = vec![
        channel(
            MAIN,
            "general",
            "Company-wide announcements and work-based matters",
            EVERYONE,
            false,
        ),
        channel(
            MAIN,
            "announce",
            "Official news from the program directors",
            EVERYONE,
            false,
        ),
        channel(
            MAIN,
            "design",
            "Pixels, flows and feedback",
            &["pavel", "lena", "marina", "olga", "katya"],
            false,
        ),
        channel(
            MAIN,
            "eng",
            "Shipping, on-call and tooling",
            &["pavel", "timur", "ilya"],
            true,
        ),
        channel(MAIN, "random", "Anything that is not work", EVERYONE, false),
        direct(MAIN, "dm-pavel-lena", "lena", &["pavel", "lena"]),
        direct(MAIN, "dm-pavel-timur", "timur", &["pavel", "timur"]),
        direct(MAIN, "dm-pavel-marina", "marina", &["pavel", "marina"]),
        direct(MAIN, "dm-pavel-denis", "denis", &["pavel", "denis"]),
        channel(
            LOUNGE,
            "cafe",
            "Everything that is not work",
            LOUNGE_MEMBERS,
            false,
        ),
        direct(LOUNGE, "dm-lena-timur", "timur", &["lena", "timur"]),
    ];

    // How Pavel left things: two chats starred, announcements muted.
    for id in ["eng", "dm-pavel-lena"] {
        chat(&mut chats, id).starred.push(PAVEL.into());
    }
    chat(&mut chats, "announce").muted.push(PAVEL.into());
    chats
}

/// The chats Pavel has unread messages in, and when he last read them: the
/// direct chat with Lena up to her “Agreed”, #random up to Olga's invitation,
/// #announce never.
pub(super) const PAVEL_LAST_READ_MINUTES_AGO: [(&str, u64); 3] =
    [("dm-pavel-lena", 258), ("announce", 2881), ("random", 200)];

/// (user, workspace) → the chat they were in last.
pub(super) fn last_opened() -> HashMap<(String, String), String> {
    HashMap::from([((PAVEL.into(), MAIN.into()), "general".into())])
}

pub(super) fn history(now: Timestamp) -> Vec<Message> {
    let mut log = Seeder {
        now,
        messages: Vec::new(),
    };

    // #general, yesterday
    log.msg("general", "marina", 1500, "Morning, team! ☀️ Reminder: the **session opening** is this Friday at 10:00 in the main hall.");
    let edited = log.msg(
        "general",
        "denis",
        1470,
        "Got it. I'll have the room list ready by Thursday afternoon.",
    );
    log.edited(&edited);

    // #general, today
    log.msg(
        "general",
        "lena",
        540,
        "Posted the new **onboarding flow** to #design — would love a second pair of eyes 👀",
    );
    let shifts = log.reacted(
        "general",
        "timur",
        512,
        "The API for the *shift schedule* is live: `GET /api/v1/shifts?week=2026-W14`.\nDocs live in [shifts.md](https://artek.example/docs/shifts).",
        &[("👍", &["lena", "marina", "pavel"]), ("✅", &["marina"])],
    );
    log.reply(&shifts, "lena", 505, "Does it filter by squad too?");
    let rolled_out = log.reply(
        &shifts,
        "timur",
        498,
        "Yes — add `?squad=orca`. Rolling out in five minutes.",
    );
    log.edited(&rolled_out);

    let client = log.reacted(
        "general",
        "pavel",
        430,
        "Moving the client to **Slint** with the femtovg renderer: no CPU rendering, no Skia.\n\n- GPU only, OpenGL through femtovg\n- 1024x768 is the floor",
        &[("🎉", &["lena", "timur", "marina", "pavel"]), ("🚀", &["lena", "timur"]), ("🔥", &["ilya"])],
    );
    log.reply(
        &client,
        "marina",
        420,
        "How does it behave on the old netbooks in the library?",
    );
    log.reply(
        &client,
        "pavel",
        402,
        "60 fps on the integrated GPU, memory stays under 40 MB.",
    );

    log.reacted(
        "general",
        "marina",
        355,
        "@channel The bus for the seaside excursion leaves at **09:15** tomorrow. Please be at the gate ten minutes early.",
        &[("🙌", &["pavel", "lena", "olga", "timur", "katya"]), ("👀", &["ilya"])],
    );
    log.msg(
        "general",
        "ilya",
        300,
        "Back from the off-site, catching up on threads now 😅",
    );
    log.reacted(
        "general",
        "olga",
        180,
        "Photos from the campfire evening are in the shared folder: [drive](https://artek.example/drive/campfire).",
        &[("❤️", &["lena", "marina", "timur", "katya", "sasha", "pavel"]), ("✨", &["marina"])],
    );
    log.msg(
        "general",
        "pavel",
        12,
        "Next up: threads and the reaction picker.",
    );
    let folded = log.msg(
        "general",
        "pavel",
        9,
        "Adding a profile card that opens over the thread panel.",
    );
    log.edited(&folded);

    // #design
    log.msg(
        "design",
        "lena",
        1380,
        "Design review at 16:00 — agenda: onboarding, empty states, dark mode.",
    );
    let sidebar = log.msg(
        "design",
        "pavel",
        220,
        "Can we make the **sidebar** collapsible at 1024px? It eats a lot of the log.",
    );
    let options = log.reacted(
        "design",
        "lena",
        214,
        "Good point. I'll prepare two options: *narrow* and *icon-only*.",
        &[("👍", &["pavel"])],
    );
    log.reply(
        &options,
        "pavel",
        209,
        "Icon-only would match Slack. Narrow is fine as a fallback.",
    );
    log.reply(
        &sidebar,
        "katya",
        150,
        "Dropped the new empty-state illustrations in the same folder ✨",
    );

    // #eng, private
    log.msg("eng", "timur", 95, "Deploying the schedule migration in ten minutes. Expect about two minutes of read-only mode.");
    log.reacted(
        "eng",
        "ilya",
        88,
        "On-call handover doc is up to date: [runbook](https://artek.example/runbook).",
        &[("✅", &["timur", "pavel"])],
    );
    log.msg(
        "eng",
        "pavel",
        41,
        "Client builds are green on Windows and Linux. macOS is next.",
    );

    // #random
    log.reacted(
        "random",
        "olga",
        200,
        "Who is up for a movie night on Saturday? 🍿",
        &[("🙌", &["denis", "sasha", "katya"]), ("😄", &["ilya"])],
    );
    log.msg("random", "sasha", 190, "+1, as long as it is not horror.");
    log.msg("random", "katya", 150, "I'll bring the popcorn.");
    log.msg(
        "random",
        "denis",
        20,
        "@pavel you are in charge of the projector again 😅",
    );

    // #announce
    log.msg(
        "announce",
        "marina",
        2880,
        "Welcome to **Artek 2026**! 🎉 This channel is for official announcements only.",
    );
    log.msg(
        "announce",
        "marina",
        600,
        "The safety briefing moved to Monday, 11:00, room 2.",
    );

    // Direct messages
    log.msg(
        "dm-pavel-lena",
        "lena",
        300,
        "Hey! Did you get a chance to look at the toolbar spacing?",
    );
    log.msg(
        "dm-pavel-lena",
        "pavel",
        262,
        "Yes, looks good. One nit: the avatar gutter could be a little wider.",
    );
    log.msg("dm-pavel-lena", "lena", 258, "Agreed, pushing a fix now 👍");
    log.reacted(
        "dm-pavel-lena",
        "lena",
        150,
        "Coffee at 15:00?",
        &[("☕", &["pavel"])],
    );
    log.msg(
        "dm-pavel-timur",
        "timur",
        75,
        "Heads-up: the staging database is down tonight from 23:00 to 23:30.",
    );
    log.msg(
        "dm-pavel-timur",
        "pavel",
        40,
        "Thanks! I'll schedule the import for the morning.",
    );
    log.msg(
        "dm-pavel-marina",
        "marina",
        520,
        "The director would like a short demo on Thursday. Could you show the client?",
    );
    log.msg(
        "dm-pavel-marina",
        "pavel",
        500,
        "Of course. I'll prepare a five-minute run-through.",
    );
    log.msg(
        "dm-pavel-denis",
        "denis",
        1290,
        "Room list is ready, sending it over tomorrow morning.",
    );

    // The other workspace
    log.msg(
        "cafe",
        "olga",
        400,
        "Fresh croissants in the kitchen, first come first served 🥐",
    );
    log.reacted(
        "cafe",
        "timur",
        380,
        "Too late.",
        &[("😂", &["olga", "katya"])],
    );

    log.messages
}

fn workspace(id: &str, member_ids: &[&str]) -> Workspace {
    Workspace {
        id: id.into(),
        name: id.into(),
        member_ids: ids(member_ids),
    }
}

fn ids(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).into()).collect()
}

fn member(
    id: &str,
    full_name: &str,
    title: &str,
    presence: Presence,
    color: u32,
    utc_offset: i32,
) -> Member {
    Member {
        id: id.into(),
        name: full_name
            .split_whitespace()
            .next()
            .unwrap_or(full_name)
            .into(),
        full_name: full_name.into(),
        title: title.into(),
        email: format!("{id}@artek.example"),
        presence,
        color,
        utc_offset,
    }
}

fn channel(
    workspace_id: &str,
    id: &str,
    topic: &str,
    member_ids: &[&str],
    is_private: bool,
) -> Chat {
    Chat {
        workspace_id: workspace_id.into(),
        id: id.into(),
        name: id.into(),
        topic: topic.into(),
        member_ids: ids(member_ids),
        is_private,
        ..Default::default()
    }
}

fn direct(workspace_id: &str, id: &str, partner_id: &str, member_ids: &[&str]) -> Chat {
    Chat {
        workspace_id: workspace_id.into(),
        id: id.into(),
        kind: ConversationKind::Direct,
        partner_id: Some(partner_id.into()),
        member_ids: ids(member_ids),
        ..Default::default()
    }
}

fn chat<'a>(chats: &'a mut [Chat], id: &str) -> &'a mut Chat {
    chats
        .iter_mut()
        .find(|chat| chat.id == id)
        .expect("seeded chat")
}

/// Writes the history, numbering the messages on the way.
struct Seeder {
    now: Timestamp,
    messages: Vec<Message>,
}

impl Seeder {
    fn msg(
        &mut self,
        chat: &str,
        author: &str,
        minutes_ago: u64,
        text: impl Into<String>,
    ) -> String {
        self.post(chat, None, author, minutes_ago, text, &[])
    }

    /// A message with reactions, given as `(emoji, who reacted)` pairs.
    fn reacted(
        &mut self,
        chat: &str,
        author: &str,
        minutes_ago: u64,
        text: impl Into<String>,
        reactions: &[(&str, &[&str])],
    ) -> String {
        let reactions: Vec<Reaction> = reactions
            .iter()
            .map(|(emoji, users)| Reaction::new(emoji, users))
            .collect();
        self.post(chat, None, author, minutes_ago, text, &reactions)
    }

    /// A reply in the thread hanging on `root`.
    fn reply(
        &mut self,
        root: &str,
        author: &str,
        minutes_ago: u64,
        text: impl Into<String>,
    ) -> String {
        let chat = self
            .messages
            .iter()
            .find(|message| message.id == root)
            .map_or(String::new(), |message| message.conversation_id.clone());
        self.post(&chat, Some(root), author, minutes_ago, text, &[])
    }

    fn edited(&mut self, id: &str) {
        if let Some(message) = self.messages.iter_mut().find(|message| message.id == id) {
            message.edited = true;
        }
    }

    fn post(
        &mut self,
        chat: &str,
        root: Option<&str>,
        author: &str,
        minutes_ago: u64,
        text: impl Into<String>,
        reactions: &[Reaction],
    ) -> String {
        let id = format!("m{}", self.messages.len() + 1);
        self.messages.push(Message {
            id: id.clone(),
            conversation_id: chat.into(),
            thread_root_id: root.map(Into::into),
            author_id: author.into(),
            at: self.now.minutes_ago(minutes_ago),
            text: text.into(),
            edited: false,
            reactions: reactions.to_vec(),
            delivered_at: Some(self.now.minutes_ago(minutes_ago)),
            // Filled in by the backend, which knows the chats.
            recipients: Vec::new(),
            read_by: Vec::new(),
        });
        id
    }
}
