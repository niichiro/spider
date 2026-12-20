use spider_proto::spider::v1::{Member, Message, Presence, Reaction};

use super::world::{Conversation, ConversationKind, Millis, Workspace, minutes_before};

use std::sync::OnceLock;

use crate::auth::Passwords;

pub(super) const MAIN: &str = "artek-2026";
pub(super) const LOUNGE: &str = "artek-lounge";

const EVERYONE: &[&str] = &[
    "pavel", "lena", "timur", "marina", "denis", "olga", "ilya", "sasha", "katya",
];
const LOUNGE_MEMBERS: &[&str] = &["lena", "timur", "olga", "katya"];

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

pub(super) fn conversations() -> Vec<Conversation> {
    let mut conversations = vec![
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
        direct(MAIN, "dm-pavel-lena", &["pavel", "lena"]),
        direct(MAIN, "dm-pavel-timur", &["pavel", "timur"]),
        direct(MAIN, "dm-pavel-marina", &["pavel", "marina"]),
        direct(MAIN, "dm-pavel-denis", &["pavel", "denis"]),
        channel(
            LOUNGE,
            "cafe",
            "Everything that is not work",
            LOUNGE_MEMBERS,
            false,
        ),
        direct(LOUNGE, "dm-lena-timur", &["lena", "timur"]),
    ];

    // How Pavel left things: two chats starred, announcements muted.
    for id in ["eng", "dm-pavel-lena"] {
        conversation(&mut conversations, id)
            .favorited
            .push(PAVEL.into());
    }
    conversation(&mut conversations, "announce")
        .muted
        .push(PAVEL.into());
    conversations
}

/// The chats Pavel has unread messages in, and when he last read them.
pub(super) const PAVEL_LAST_READ_MINUTES_AGO: [(&str, i64); 3] =
    [("dm-pavel-lena", 258), ("announce", 2881), ("random", 200)];

pub(super) fn history(now: Millis) -> Vec<Message> {
    let mut seeder = Seeder {
        now,
        messages: Vec::new(),
    };

    // #general, yesterday
    seeder.msg("general", "marina", 1500, "Morning, team! ☀️ Reminder: the **session opening** is this Friday at 10:00 in the main hall.");
    let edited = seeder.msg(
        "general",
        "denis",
        1470,
        "Got it. I'll have the room list ready by Thursday afternoon.",
    );
    seeder.edited(&edited);

    // #general, today
    seeder.msg(
        "general",
        "lena",
        540,
        "Posted the new **onboarding flow** to #design — would love a second pair of eyes 👀",
    );
    let shifts = seeder.reacted(
        "general",
        "timur",
        512,
        "The API for the *shift schedule* is live: `GET /api/v1/shifts?week=2026-W14`.\nDocs live in [shifts.md](https://artek.example/docs/shifts).",
        &[("👍", &["lena", "marina", "pavel"]), ("✅", &["marina"])],
    );
    seeder.reply(&shifts, "lena", 505, "Does it filter by squad too?");
    let rolled_out = seeder.reply(
        &shifts,
        "timur",
        498,
        "Yes — add `?squad=orca`. Rolling out in five minutes.",
    );
    seeder.edited(&rolled_out);

    let client = seeder.reacted(
        "general",
        "pavel",
        430,
        "Moving the client to **Slint** with the femtovg renderer: no CPU rendering, no Skia.\n\n- GPU only, OpenGL through femtovg\n- 1024x768 is the floor",
        &[("🎉", &["lena", "timur", "marina", "pavel"]), ("🚀", &["lena", "timur"]), ("🔥", &["ilya"])],
    );
    seeder.reply(
        &client,
        "marina",
        420,
        "How does it behave on the old netbooks in the library?",
    );
    seeder.reply(
        &client,
        "pavel",
        402,
        "60 fps on the integrated GPU, memory stays under 40 MB.",
    );

    seeder.reacted(
        "general",
        "marina",
        355,
        "@channel The bus for the seaside excursion leaves at **09:15** tomorrow. Please be at the gate ten minutes early.",
        &[("🙌", &["pavel", "lena", "olga", "timur", "katya"]), ("👀", &["ilya"])],
    );
    seeder.msg(
        "general",
        "ilya",
        300,
        "Back from the off-site, catching up on threads now 😅",
    );
    seeder.reacted(
        "general",
        "olga",
        180,
        "Photos from the campfire evening are in the shared folder: [drive](https://artek.example/drive/campfire).",
        &[("❤️", &["lena", "marina", "timur", "katya", "sasha", "pavel"]), ("✨", &["marina"])],
    );
    seeder.msg(
        "general",
        "pavel",
        12,
        "Next up: threads and the reaction picker.",
    );
    let folded = seeder.msg(
        "general",
        "pavel",
        9,
        "Adding a profile card that opens over the thread panel.",
    );
    seeder.edited(&folded);

    // #design
    seeder.msg(
        "design",
        "lena",
        1380,
        "Design review at 16:00 — agenda: onboarding, empty states, dark mode.",
    );
    let sidebar = seeder.msg(
        "design",
        "pavel",
        220,
        "Can we make the **sidebar** collapsible at 1024px? It eats a lot of the log.",
    );
    let options = seeder.reacted(
        "design",
        "lena",
        214,
        "Good point. I'll prepare two options: *narrow* and *icon-only*.",
        &[("👍", &["pavel"])],
    );
    seeder.reply(
        &options,
        "pavel",
        209,
        "Icon-only would match Slack. Narrow is fine as a fallback.",
    );
    seeder.reply(
        &sidebar,
        "katya",
        150,
        "Dropped the new empty-state illustrations in the same folder ✨",
    );

    // #eng, private
    seeder.msg("eng", "timur", 95, "Deploying the schedule migration in ten minutes. Expect about two minutes of read-only mode.");
    seeder.reacted(
        "eng",
        "ilya",
        88,
        "On-call handover doc is up to date: [runbook](https://artek.example/runbook).",
        &[("✅", &["timur", "pavel"])],
    );
    seeder.msg(
        "eng",
        "pavel",
        41,
        "Client builds are green on Windows and Linux. macOS is next.",
    );

    // #random
    seeder.reacted(
        "random",
        "olga",
        200,
        "Who is up for a movie night on Saturday? 🍿",
        &[("🙌", &["denis", "sasha", "katya"]), ("😄", &["ilya"])],
    );
    seeder.msg("random", "sasha", 190, "+1, as long as it is not horror.");
    seeder.msg("random", "katya", 150, "I'll bring the popcorn.");
    seeder.msg(
        "random",
        "denis",
        20,
        "@pavel you are in charge of the projector again 😅",
    );

    // #announce
    seeder.msg(
        "announce",
        "marina",
        2880,
        "Welcome to **Artek 2026**! 🎉 This channel is for official announcements only.",
    );
    seeder.msg(
        "announce",
        "marina",
        600,
        "The safety briefing moved to Monday, 11:00, room 2.",
    );

    // Direct messages
    seeder.msg(
        "dm-pavel-lena",
        "lena",
        300,
        "Hey! Did you get a chance to look at the toolbar spacing?",
    );
    seeder.msg(
        "dm-pavel-lena",
        "pavel",
        262,
        "Yes, looks good. One nit: the avatar gutter could be a little wider.",
    );
    seeder.msg("dm-pavel-lena", "lena", 258, "Agreed, pushing a fix now 👍");
    seeder.reacted(
        "dm-pavel-lena",
        "lena",
        150,
        "Coffee at 15:00?",
        &[("☕", &["pavel"])],
    );
    seeder.msg(
        "dm-pavel-timur",
        "timur",
        75,
        "Heads-up: the staging database is down tonight from 23:00 to 23:30.",
    );
    seeder.msg(
        "dm-pavel-timur",
        "pavel",
        40,
        "Thanks! I'll schedule the import for the morning.",
    );
    seeder.msg(
        "dm-pavel-marina",
        "marina",
        520,
        "The director would like a short demo on Thursday. Could you show the client?",
    );
    seeder.msg(
        "dm-pavel-marina",
        "pavel",
        500,
        "Of course. I'll prepare a five-minute run-through.",
    );
    seeder.msg(
        "dm-pavel-denis",
        "denis",
        1290,
        "Room list is ready, sending it over tomorrow morning.",
    );

    // The other workspace
    seeder.msg(
        "cafe",
        "olga",
        400,
        "Fresh croissants in the kitchen, first come first served 🥐",
    );
    seeder.reacted(
        "cafe",
        "timur",
        380,
        "Too late.",
        &[("😂", &["olga", "katya"])],
    );

    seeder.messages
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
        presence: i32::from(presence),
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
) -> Conversation {
    Conversation {
        workspace_id: workspace_id.into(),
        id: id.into(),
        name: id.into(),
        topic: topic.into(),
        member_ids: ids(member_ids),
        is_private,
        ..Default::default()
    }
}

fn direct(workspace_id: &str, id: &str, member_ids: &[&str]) -> Conversation {
    Conversation {
        workspace_id: workspace_id.into(),
        id: id.into(),
        kind: ConversationKind::Direct,
        member_ids: ids(member_ids),
        ..Default::default()
    }
}

fn conversation<'a>(conversations: &'a mut [Conversation], id: &str) -> &'a mut Conversation {
    conversations
        .iter_mut()
        .find(|conversation| conversation.id == id)
        .expect("seeded chat")
}

/// Writes the history, numbering the messages on the way.
struct Seeder {
    now: Millis,
    messages: Vec<Message>,
}

impl Seeder {
    fn msg(
        &mut self,
        conversation: &str,
        author: &str,
        minutes_ago: i64,
        text: impl Into<String>,
    ) -> String {
        self.post(conversation, None, author, minutes_ago, text, &[])
    }

    fn reacted(
        &mut self,
        conversation: &str,
        author: &str,
        minutes_ago: i64,
        text: impl Into<String>,
        reactions: &[(&str, &[&str])],
    ) -> String {
        let reactions: Vec<Reaction> = reactions
            .iter()
            .map(|(emoji, users)| Reaction {
                emoji: (*emoji).into(),
                user_ids: ids(users),
            })
            .collect();
        self.post(conversation, None, author, minutes_ago, text, &reactions)
    }

    fn reply(
        &mut self,
        root: &str,
        author: &str,
        minutes_ago: i64,
        text: impl Into<String>,
    ) -> String {
        let conversation = self
            .messages
            .iter()
            .find(|message| message.id == root)
            .map_or(String::new(), |message| message.conversation_id.clone());
        self.post(&conversation, Some(root), author, minutes_ago, text, &[])
    }

    fn edited(&mut self, id: &str) {
        if let Some(message) = self.messages.iter_mut().find(|message| message.id == id) {
            message.edited_ms = message.created_ms;
        }
    }

    fn post(
        &mut self,
        conversation: &str,
        root: Option<&str>,
        author: &str,
        minutes_ago: i64,
        text: impl Into<String>,
        reactions: &[Reaction],
    ) -> String {
        let id = format!("m{}", self.messages.len() + 1);
        self.messages.push(Message {
            id: id.clone(),
            conversation_id: conversation.into(),
            thread_root_id: root.unwrap_or_default().into(),
            author_id: author.into(),
            created_ms: minutes_before(self.now, minutes_ago),
            text: text.into(),
            reactions: reactions.to_vec(),
            // Filled in by the world, which knows the chats.
            ..Default::default()
        });
        id
    }
}

/// Every mock account's password; the mock keeps nothing worth protecting.
pub const DEMO_PASSWORD: &str = "spider-demo";

#[derive(Debug, PartialEq)]
pub struct DemoAccount {
    pub email: String,
    pub password: String,
}

pub fn demo_accounts() -> Vec<DemoAccount> {
    members()
        .into_iter()
        .map(|member| DemoAccount {
            email: member.email,
            password: DEMO_PASSWORD.to_owned(),
        })
        .collect()
}

/// Made once: hashing is slow by design.
pub fn passwords() -> &'static Passwords {
    static PASSWORDS: OnceLock<Passwords> = OnceLock::new();
    PASSWORDS.get_or_init(|| {
        Passwords::same_password(
            members().into_iter().map(|member| member.email),
            DEMO_PASSWORD,
        )
    })
}
