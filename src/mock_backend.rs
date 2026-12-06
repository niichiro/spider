//! In-memory backend with enough seed data to exercise every screen.

use std::collections::HashMap;

use crate::backend::{Backend, SignInError};
use crate::model::{
    Conversation, ConversationKind, Member, Message, Presence, Reaction, Session, Timestamp,
    Workspace,
};

const MAIN: &str = "artek-2026";
const LOUNGE: &str = "artek-lounge";
const EVERYONE: &[&str] = &[
    "pavel", "lena", "timur", "marina", "denis", "olga", "ilya", "sasha", "katya",
];

#[derive(Default)]
struct Chat {
    workspace_id: String,
    id: String,
    kind: ConversationKind,
    name: String,
    topic: String,
    /// The other participant of a direct chat.
    partner_id: Option<String>,
    member_ids: Vec<String>,
    is_private: bool,
    starred: Vec<String>,
    muted: Vec<String>,
    /// user → (unread messages, unread mentions)
    unread: HashMap<String, (u32, u32)>,
}

pub struct MockBackend {
    workspaces: Vec<Workspace>,
    members: Vec<Member>,
    /// The access scope of each workspace: the emails allowed to enter it.
    access: HashMap<&'static str, Vec<String>>,
    chats: Vec<Chat>,
    messages: Vec<Message>,
    next_id: u64,
    /// (user, workspace) → the chat they were in last.
    last_opened: HashMap<(String, String), String>,
}

impl Default for MockBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MockBackend {
    pub fn new() -> Self {
        let mut backend = Self {
            workspaces: vec![
                workspace(MAIN, EVERYONE),
                workspace(LOUNGE, &["lena", "timur", "olga", "katya"]),
            ],
            access: [
                (MAIN, emails(EVERYONE)),
                (LOUNGE, emails(&["lena", "timur", "olga", "katya"])),
            ]
            .into(),
            members: vec![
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
            ],
            chats: seed_chats(),
            messages: Vec::new(),
            next_id: 0,
            last_opened: HashMap::from([(("pavel".into(), MAIN.into()), "general".into())]),
        };
        let mut seeder = Seeder {
            now: Timestamp::now(),
            messages: Vec::new(),
        };
        seed_history(&mut seeder);
        backend.next_id = seeder.messages.len() as u64 + 1;
        backend.messages = seeder.messages;
        backend
    }

    fn present_chat(&self, chat: &Chat, user_id: &str) -> Conversation {
        // A direct chat is named after the other person and described by what they do.
        let partner = match chat.partner_id.as_deref().and_then(|id| self.member(id)) {
            Some(partner) if chat.kind == ConversationKind::Direct => Some(partner),
            _ => None,
        };
        Conversation {
            id: chat.id.clone(),
            kind: chat.kind,
            name: partner
                .as_ref()
                .map_or_else(|| chat.name.clone(), |partner| partner.full_name.clone()),
            topic: partner
                .as_ref()
                .map_or_else(|| chat.topic.clone(), |partner| partner.title.clone()),
            partner_id: chat.partner_id.clone(),
            member_ids: chat.member_ids.clone(),
            is_private: chat.is_private,
            favorite: chat.starred.iter().any(|id| id == user_id),
            muted: chat.muted.iter().any(|id| id == user_id),
            unread: chat.unread.get(user_id).map_or(0, |counts| counts.0),
            mentions: chat.unread.get(user_id).map_or(0, |counts| counts.1),
        }
    }
}

fn workspace(id: &str, member_ids: &[&str]) -> Workspace {
    Workspace {
        id: id.into(),
        name: id.into(),
        member_ids: ids(member_ids),
    }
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
        email: email(id),
        presence,
        color,
        utc_offset,
    }
}

fn email(id: &str) -> String {
    format!("{id}@artek.example")
}

fn emails(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| email(id)).collect()
}

fn ids(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).into()).collect()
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

fn seed_chats() -> Vec<Chat> {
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
            &["lena", "timur", "olga", "katya"],
            false,
        ),
        direct(LOUNGE, "dm-lena-timur", "timur", &["lena", "timur"]),
    ];

    // How Pavel left things: two chats starred, announcements muted, some unread.
    for (id, starred, muted, unread, mentions) in [
        ("eng", true, false, 0, 0),
        ("dm-pavel-lena", true, false, 1, 0),
        ("announce", false, true, 2, 0),
        ("random", false, false, 3, 1),
    ] {
        let chat = chats
            .iter_mut()
            .find(|chat| chat.id == id)
            .expect("seeded chat");
        if starred {
            chat.starred.push("pavel".into());
        }
        if muted {
            chat.muted.push("pavel".into());
        }
        if unread > 0 {
            chat.unread.insert("pavel".into(), (unread, mentions));
        }
    }
    chats
}

struct Seeder {
    now: Timestamp,
    messages: Vec<Message>,
}

impl Seeder {
    fn push(
        &mut self,
        conversation: &str,
        root: Option<String>,
        author: &str,
        at: Timestamp,
        text: &str,
        reactions: &[Reaction],
    ) -> String {
        let id = format!("m{}", self.messages.len() + 1);
        self.messages.push(Message {
            id: id.clone(),
            conversation_id: conversation.into(),
            thread_root_id: root,
            author_id: author.into(),
            at,
            text: text.into(),
            edited: false,
            reactions: reactions.to_vec(),
        });
        id
    }

    fn msg(
        &mut self,
        conversation: &str,
        author: &str,
        minutes_ago: u64,
        text: &str,
        reactions: &[Reaction],
    ) -> String {
        let at = self.now.minutes_ago(minutes_ago);
        self.push(conversation, None, author, at, text, reactions)
    }

    fn reply(&mut self, root: &str, author: &str, minutes_ago: u64, text: &str) -> String {
        let conversation = self
            .messages
            .iter()
            .find(|message| message.id == root)
            .map_or_else(String::new, |message| message.conversation_id.clone());
        let at = self.now.minutes_ago(minutes_ago);
        self.push(&conversation, Some(root.into()), author, at, text, &[])
    }

    fn mark_edited(&mut self, id: &str) {
        if let Some(message) = self.messages.iter_mut().find(|message| message.id == id) {
            message.edited = true;
        }
    }
}

fn seed_history(s: &mut Seeder) {
    const MENTION: &str = "<font color=\"#1264a3\">";
    let reactions = |entries: &[(&str, &[&str])]| -> Vec<Reaction> {
        entries
            .iter()
            .map(|(emoji, users)| Reaction::new(emoji, users))
            .collect()
    };

    // #general, yesterday
    s.msg("general", "marina", 1500, "Morning, team! ☀️ Reminder: the **session opening** is this Friday at 10:00 in the main hall.", &[]);
    let edited = s.msg(
        "general",
        "denis",
        1470,
        "Got it. I'll have the room list ready by Thursday afternoon.",
        &[],
    );
    s.mark_edited(&edited);

    // #general, today
    s.msg(
        "general",
        "lena",
        540,
        "Posted the new **onboarding flow** to #design — would love a second pair of eyes 👀",
        &[],
    );
    let shifts = s.msg(
        "general",
        "timur",
        512,
        "The API for the *shift schedule* is live: `GET /api/v1/shifts?week=2026-W14`.\nDocs live in [shifts.md](https://artek.example/docs/shifts).",
        &reactions(&[("👍", &["lena", "marina", "pavel"]), ("✅", &["marina"])]),
    );
    s.reply(&shifts, "lena", 505, "Does it filter by squad too?");
    let rolled_out = s.reply(
        &shifts,
        "timur",
        498,
        "Yes — add `?squad=orca`. Rolling out in five minutes.",
    );
    s.mark_edited(&rolled_out);

    let client = s.msg(
        "general",
        "pavel",
        430,
        "Moving the client to **Slint** with the femtovg renderer: no CPU rendering, no Skia.\n\n- GPU only, OpenGL through femtovg\n- 1024x768 is the floor",
        &reactions(&[("🎉", &["lena", "timur", "marina", "pavel"]), ("🚀", &["lena", "timur"]), ("🔥", &["ilya"])]),
    );
    s.reply(
        &client,
        "marina",
        420,
        "How does it behave on the old netbooks in the library?",
    );
    s.reply(
        &client,
        "pavel",
        402,
        "60 fps on the integrated GPU, memory stays under 40 MB.",
    );

    s.msg(
        "general",
        "marina",
        355,
        &format!("{MENTION}@channel</font> The bus for the seaside excursion leaves at **09:15** tomorrow. Please be at the gate ten minutes early."),
        &reactions(&[("🙌", &["pavel", "lena", "olga", "timur", "katya"]), ("👀", &["ilya"])]),
    );
    s.msg(
        "general",
        "ilya",
        300,
        "Back from the off-site, catching up on threads now 😅",
        &[],
    );
    s.msg(
        "general",
        "olga",
        180,
        "Photos from the campfire evening are in the shared folder: [drive](https://artek.example/drive/campfire).",
        &reactions(&[("❤️", &["lena", "marina", "timur", "katya", "sasha", "pavel"]), ("✨", &["marina"])]),
    );
    s.msg(
        "general",
        "pavel",
        12,
        "Next up: threads and the reaction picker.",
        &[],
    );
    let folded = s.msg(
        "general",
        "pavel",
        9,
        "Adding a profile card that opens over the thread panel.",
        &[],
    );
    s.mark_edited(&folded);

    // #design
    s.msg(
        "design",
        "lena",
        1380,
        "Design review at 16:00 — agenda: onboarding, empty states, dark mode.",
        &[],
    );
    let sidebar = s.msg(
        "design",
        "pavel",
        220,
        "Can we make the **sidebar** collapsible at 1024px? It eats a lot of the log.",
        &[],
    );
    let options = s.msg(
        "design",
        "lena",
        214,
        "Good point. I'll prepare two options: *narrow* and *icon-only*.",
        &reactions(&[("👍", &["pavel"])]),
    );
    s.reply(
        &options,
        "pavel",
        209,
        "Icon-only would match Slack. Narrow is fine as a fallback.",
    );
    s.reply(
        &sidebar,
        "katya",
        150,
        "Dropped the new empty-state illustrations in the same folder ✨",
    );

    // #eng, private
    s.msg("eng", "timur", 95, "Deploying the schedule migration in ten minutes. Expect about two minutes of read-only mode.", &[]);
    s.msg(
        "eng",
        "ilya",
        88,
        "On-call handover doc is up to date: [runbook](https://artek.example/runbook).",
        &reactions(&[("✅", &["timur", "pavel"])]),
    );
    s.msg(
        "eng",
        "pavel",
        41,
        "Client builds are green on Windows and Linux. macOS is next.",
        &[],
    );

    // #random
    s.msg(
        "random",
        "olga",
        200,
        "Who is up for a movie night on Saturday? 🍿",
        &reactions(&[("🙌", &["denis", "sasha", "katya"]), ("😄", &["ilya"])]),
    );
    s.msg(
        "random",
        "sasha",
        190,
        "+1, as long as it is not horror.",
        &[],
    );
    s.msg("random", "katya", 150, "I'll bring the popcorn.", &[]);
    s.msg(
        "random",
        "denis",
        20,
        &format!("{MENTION}@pavel</font> you are in charge of the projector again 😅"),
        &[],
    );

    // #announce
    s.msg(
        "announce",
        "marina",
        2880,
        "Welcome to **Artek 2026**! 🎉 This channel is for official announcements only.",
        &[],
    );
    s.msg(
        "announce",
        "marina",
        600,
        "The safety briefing moved to Monday, 11:00, room 2.",
        &[],
    );

    // Direct messages
    s.msg(
        "dm-pavel-lena",
        "lena",
        300,
        "Hey! Did you get a chance to look at the toolbar spacing?",
        &[],
    );
    s.msg(
        "dm-pavel-lena",
        "pavel",
        262,
        "Yes, looks good. One nit: the avatar gutter could be a little wider.",
        &[],
    );
    s.msg(
        "dm-pavel-lena",
        "lena",
        258,
        "Agreed, pushing a fix now 👍",
        &[],
    );
    s.msg(
        "dm-pavel-lena",
        "lena",
        150,
        "Coffee at 15:00?",
        &reactions(&[("☕", &["pavel"])]),
    );
    s.msg(
        "dm-pavel-timur",
        "timur",
        75,
        "Heads-up: the staging database is down tonight from 23:00 to 23:30.",
        &[],
    );
    s.msg(
        "dm-pavel-timur",
        "pavel",
        40,
        "Thanks! I'll schedule the import for the morning.",
        &[],
    );
    s.msg(
        "dm-pavel-marina",
        "marina",
        520,
        "The director would like a short demo on Thursday. Could you show the client?",
        &[],
    );
    s.msg(
        "dm-pavel-marina",
        "pavel",
        500,
        "Of course. I'll prepare a five-minute run-through.",
        &[],
    );
    s.msg(
        "dm-pavel-denis",
        "denis",
        1290,
        "Room list is ready, sending it over tomorrow morning.",
        &[],
    );

    // The other workspace
    s.msg(
        "cafe",
        "olga",
        400,
        "Fresh croissants in the kitchen, first come first served 🥐",
        &[],
    );
    s.msg(
        "cafe",
        "timur",
        380,
        "Too late.",
        &reactions(&[("😂", &["olga", "katya"])]),
    );
}

fn is_email(address: &str) -> bool {
    address.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
    }) && !address.chars().any(char::is_whitespace)
}

impl Backend for MockBackend {
    fn workspaces(&self) -> Vec<Workspace> {
        self.workspaces.clone()
    }

    fn sign_in(&self, workspace_id: &str, email: &str) -> Result<Session, SignInError> {
        let email = email.trim();
        let workspace = self
            .workspaces
            .iter()
            .find(|workspace| workspace.id == workspace_id)
            .ok_or_else(|| SignInError::UnknownWorkspace(workspace_id.into()))?;
        if !is_email(email) {
            return Err(SignInError::InvalidEmail(email.into()));
        }
        // The scope kept for the workspace is the single source of truth.
        let in_scope = self
            .access
            .get(workspace.id.as_str())
            .is_some_and(|emails| {
                emails
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(email))
            });
        in_scope
            .then(|| {
                self.members.iter().find(|member| {
                    member.email.eq_ignore_ascii_case(email)
                        && workspace.member_ids.contains(&member.id)
                })
            })
            .flatten()
            .map_or_else(
                || {
                    Err(SignInError::NotMember {
                        email: email.into(),
                        workspace: workspace.name.clone(),
                    })
                },
                |member| {
                    Ok(Session {
                        user_id: member.id.clone(),
                        workspace_id: workspace.id.clone(),
                        resume_at: self
                            .last_opened
                            .get(&(member.id.clone(), workspace.id.clone()))
                            .cloned(),
                    })
                },
            )
    }

    fn sign_in_hints(&self) -> Vec<String> {
        self.access[MAIN].iter().take(3).cloned().collect()
    }

    fn member(&self, id: &str) -> Option<Member> {
        self.members.iter().find(|member| member.id == id).cloned()
    }

    fn members(&self, workspace_id: &str) -> Vec<Member> {
        self.workspaces
            .iter()
            .find(|workspace| workspace.id == workspace_id)
            .map_or_else(Vec::new, |workspace| {
                workspace
                    .member_ids
                    .iter()
                    .filter_map(|id| self.member(id))
                    .collect()
            })
    }

    fn conversations(&self, workspace_id: &str, user_id: &str) -> Vec<Conversation> {
        let mut list: Vec<Conversation> = self
            .chats
            .iter()
            .filter(|chat| {
                chat.workspace_id == workspace_id && chat.member_ids.iter().any(|id| id == user_id)
            })
            .map(|chat| self.present_chat(chat, user_id))
            .collect();
        list.sort_by_key(|conversation| conversation.name.to_lowercase());
        list
    }

    fn mark_read(&mut self, user_id: &str, conversation_id: &str) {
        if let Some(chat) = self
            .chats
            .iter_mut()
            .find(|chat| chat.id == conversation_id)
        {
            chat.unread.remove(user_id);
            // Opening a chat is also where the next session resumes.
            let key = (user_id.to_string(), chat.workspace_id.clone());
            self.last_opened.insert(key, conversation_id.to_string());
        }
    }

    fn history(&self, conversation_id: &str) -> Vec<Message> {
        let mut history: Vec<Message> = self
            .messages
            .iter()
            .filter(|message| message.conversation_id == conversation_id)
            .cloned()
            .collect();
        history.sort_by_key(|message| message.at);
        history
    }

    fn thread(&self, root_id: &str) -> Vec<Message> {
        let mut replies: Vec<Message> = self
            .messages
            .iter()
            .filter(|message| message.thread_root_id.as_deref() == Some(root_id))
            .cloned()
            .collect();
        replies.sort_by_key(|message| message.at);
        replies
    }

    fn message(&self, id: &str) -> Option<Message> {
        self.messages
            .iter()
            .find(|message| message.id == id)
            .cloned()
    }

    fn send(
        &mut self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        author_id: &str,
        text: String,
    ) -> Message {
        self.next_id += 1;
        let message = Message {
            id: format!("m{}", self.next_id),
            conversation_id: conversation_id.into(),
            thread_root_id: thread_root_id.map(Into::into),
            author_id: author_id.into(),
            at: Timestamp::now(),
            text,
            edited: false,
            reactions: Vec::new(),
        };
        self.messages.push(message.clone());

        // Everyone else in the chat gets one more unread message, and one
        // more mention when the text names them. A thread reply only mentions.
        let Self { chats, members, .. } = self;
        if let Some(chat) = chats.iter_mut().find(|chat| chat.id == conversation_id) {
            let mentioned = |id: &str| {
                members.iter().any(|member| {
                    member.id == id
                        && message
                            .text
                            .to_lowercase()
                            .contains(&format!("@{}", member.name.to_lowercase()))
                })
            };
            let others: Vec<String> = chat
                .member_ids
                .iter()
                .filter(|id| *id != author_id)
                .cloned()
                .collect();
            for id in others {
                let counts = chat.unread.entry(id.clone()).or_default();
                if thread_root_id.is_none() {
                    counts.0 += 1;
                }
                if mentioned(&id) {
                    counts.1 += 1;
                }
            }
        }
        message
    }

    fn toggle_reaction(
        &mut self,
        message_id: &str,
        emoji: &str,
        label: &str,
        user_id: &str,
    ) -> Option<Message> {
        let message = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)?;
        match message
            .reactions
            .iter()
            .position(|reaction| reaction.emoji == emoji)
        {
            Some(index) => {
                let reaction = &mut message.reactions[index];
                match reaction.user_ids.iter().position(|id| id == user_id) {
                    Some(offset) => {
                        reaction.user_ids.remove(offset);
                        if reaction.user_ids.is_empty() {
                            message.reactions.remove(index);
                        }
                    }
                    None => reaction.user_ids.push(user_id.into()),
                }
            }
            None => message.reactions.push(Reaction {
                emoji: emoji.into(),
                label: label.into(),
                user_ids: vec![user_id.into()],
            }),
        }
        Some(message.clone())
    }

    fn set_favorite(&mut self, user_id: &str, conversation_id: &str, favorite: bool) {
        if let Some(chat) = self
            .chats
            .iter_mut()
            .find(|chat| chat.id == conversation_id)
        {
            chat.starred.retain(|id| id != user_id);
            if favorite {
                chat.starred.push(user_id.into());
            }
        }
    }

    fn set_muted(&mut self, user_id: &str, conversation_id: &str, muted: bool) {
        if let Some(chat) = self
            .chats
            .iter_mut()
            .find(|chat| chat.id == conversation_id)
        {
            chat.muted.retain(|id| id != user_id);
            if muted {
                chat.muted.push(user_id.into());
            }
        }
    }

    fn open_direct(&mut self, user_id: &str, partner_id: &str) -> Conversation {
        let is_pair = |chat: &Chat| is_direct_pair(chat, user_id, partner_id);
        if !self.chats.iter().any(is_pair) {
            let workspace_id = self
                .workspaces
                .iter()
                .find(|workspace| workspace.member_ids.iter().any(|id| id == user_id))
                .map_or_else(String::new, |workspace| workspace.id.clone());
            self.chats.push(Chat {
                workspace_id,
                id: format!("dm-{user_id}-{partner_id}"),
                kind: ConversationKind::Direct,
                partner_id: Some(partner_id.into()),
                member_ids: ids(&[user_id, partner_id]),
                ..Default::default()
            });
        }
        // The chat pushed above is the last one; otherwise the pair has exactly one.
        let index = self.chats.iter().rposition(is_pair).expect("just pushed");
        self.present_chat(&self.chats[index], user_id)
    }
}

fn is_direct_pair(chat: &Chat, user_id: &str, partner_id: &str) -> bool {
    chat.kind == ConversationKind::Direct
        && chat.member_ids.iter().any(|id| id == user_id)
        && chat.member_ids.iter().any(|id| id == partner_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "pavel";
    const MY_EMAIL: &str = "pavel@artek.example";

    fn signed_in() -> (MockBackend, Session) {
        let backend = MockBackend::new();
        let session = backend.sign_in(MAIN, MY_EMAIL).expect("in scope");
        (backend, session)
    }

    fn chat_id(backend: &MockBackend, session: &Session, name: &str) -> String {
        backend
            .conversations(&session.workspace_id, &session.user_id)
            .into_iter()
            .find(|conversation| conversation.name == name)
            .map(|conversation| conversation.id)
            .expect("seeded chat")
    }

    #[test]
    fn an_email_in_the_scope_enters_its_workspace() {
        let backend = MockBackend::new();
        let session = backend
            .sign_in(MAIN, " Lena@artek.example ")
            .expect("in scope");
        assert_eq!(session.user_id, "lena");
        assert_eq!(session.workspace_id, MAIN);
    }

    #[test]
    fn an_email_outside_the_scope_is_turned_away() {
        let backend = MockBackend::new();
        let error = backend.sign_in(MAIN, "guest@artek.example").unwrap_err();
        assert_eq!(
            error,
            SignInError::NotMember {
                email: "guest@artek.example".into(),
                workspace: MAIN.into()
            }
        );
    }

    #[test]
    fn the_scope_belongs_to_the_workspace() {
        let backend = MockBackend::new();
        assert!(matches!(
            backend.sign_in(LOUNGE, MY_EMAIL),
            Err(SignInError::NotMember { .. })
        ));
        let session = backend
            .sign_in(LOUNGE, "lena@artek.example")
            .expect("lena is in the lounge");
        assert_eq!(session.workspace_id, LOUNGE);
        let names: Vec<String> = backend
            .conversations(LOUNGE, "lena")
            .into_iter()
            .map(|conversation| conversation.name)
            .collect();
        assert_eq!(names, ["cafe", "Timur Aliyev"]);
    }

    #[test]
    fn unknown_workspaces_and_malformed_addresses_are_rejected() {
        let backend = MockBackend::new();
        assert_eq!(
            backend.sign_in("nope", MY_EMAIL).unwrap_err(),
            SignInError::UnknownWorkspace("nope".into())
        );
        assert_eq!(
            backend.sign_in(MAIN, "not-an-email").unwrap_err(),
            SignInError::InvalidEmail("not-an-email".into())
        );
    }

    #[test]
    fn conversations_carry_the_lists_and_flags_of_the_user() {
        let (backend, session) = signed_in();
        let list = backend.conversations(&session.workspace_id, ME);

        let channels: Vec<&str> = list
            .iter()
            .filter(|c| c.kind == ConversationKind::Channel)
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(channels, ["announce", "design", "eng", "general", "random"]);

        let favorites: Vec<&str> = list
            .iter()
            .filter(|c| c.favorite)
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(favorites, ["eng", "dm-pavel-lena"]);

        let find = |name: &str| list.iter().find(|c| c.name == name).expect("chat");
        assert!(find("announce").muted);
        assert_eq!((find("random").unread, find("random").mentions), (3, 1));
        let lena = find("Lena Mironova");
        assert_eq!(
            (lena.kind, lena.partner_id.as_deref(), lena.topic.as_str()),
            (ConversationKind::Direct, Some("lena"), "Product Designer")
        );
        assert!(find("eng").is_private);
    }

    #[test]
    fn opening_a_chat_clears_what_was_unread() {
        let (mut backend, session) = signed_in();
        let random = chat_id(&backend, &session, "random");
        backend.mark_read(ME, &random);

        let state_of = |name: &str| {
            backend
                .conversations(&session.workspace_id, ME)
                .into_iter()
                .find(|c| c.name == name)
                .map(|c| (c.unread, c.mentions))
        };
        assert_eq!(state_of("random"), Some((0, 0)));
        // The other chats keep their counters.
        assert_eq!(state_of("announce"), Some((2, 0)));
    }

    #[test]
    fn reactions_toggle_per_user() {
        let (mut backend, session) = signed_in();
        let general = chat_id(&backend, &session, "general");
        let message = backend
            .history(&general)
            .into_iter()
            .find(|message| message.reactions.iter().any(|r| r.emoji == "🔥"))
            .expect("message with a fire");
        let id = message.id.as_str();
        let count = |message: &Message, emoji: &str| {
            message
                .reactions
                .iter()
                .find(|r| r.emoji == emoji)
                .map(|r| r.user_ids.len())
        };

        let added = backend
            .toggle_reaction(id, "🔥", "fire", ME)
            .expect("message");
        assert_eq!(count(&added, "🔥"), Some(2));
        let taken_off = backend
            .toggle_reaction(id, "🔥", "fire", ME)
            .expect("message");
        assert_eq!(count(&taken_off, "🔥"), Some(1));

        // Taking the last person off drops the reaction.
        let fresh = backend
            .toggle_reaction(id, "💯", "hundred", ME)
            .expect("message");
        assert_eq!(count(&fresh, "💯"), Some(1));
        let dropped = backend
            .toggle_reaction(id, "💯", "hundred", ME)
            .expect("message");
        assert_eq!(count(&dropped, "💯"), None);
    }

    #[test]
    fn a_reply_joins_the_thread_of_its_root() {
        let (mut backend, session) = signed_in();
        let general = chat_id(&backend, &session, "general");
        let root = backend
            .history(&general)
            .into_iter()
            .find(|m| m.reactions.iter().any(|r| r.emoji == "👍"))
            .expect("root");

        let reply = backend.send(&general, Some(&root.id), ME, "On it.".into());
        assert_eq!(reply.thread_root_id.as_deref(), Some(root.id.as_str()));
        let replies = backend.thread(&root.id);
        assert_eq!(replies.len(), 3);
        assert_eq!(replies.last().map(|m| m.text.as_str()), Some("On it."));
        // It is a reply, not a new line in the channel.
        assert!(
            !backend
                .history(&general)
                .iter()
                .any(|m| m.id == reply.id && m.thread_root_id.is_none())
        );
    }

    #[test]
    fn a_new_message_is_unread_for_everyone_else_and_counts_mentions() {
        let (mut backend, session) = signed_in();
        let general = chat_id(&backend, &session, "general");

        backend.send(&general, None, "lena", "Thanks @pavel and @timur!".into());

        let unread_of = |user: &str| {
            backend
                .conversations(&session.workspace_id, user)
                .into_iter()
                .find(|c| c.id == general)
                .map(|c| (c.unread, c.mentions))
        };
        assert_eq!(unread_of("pavel"), Some((1, 1)));
        assert_eq!(unread_of("timur"), Some((1, 1)));
        assert_eq!(unread_of("olga"), Some((1, 0)));
        assert_eq!(unread_of("lena"), Some((0, 0)));
    }

    #[test]
    fn a_direct_chat_is_opened_once() {
        let (mut backend, session) = signed_in();
        let first = backend.open_direct(ME, "olga");
        assert_eq!(
            (first.kind, first.name.as_str()),
            (ConversationKind::Direct, "Olga Belova")
        );
        let second = backend.open_direct(ME, "olga");
        assert_eq!(first.id, second.id);
        let directs = backend
            .conversations(&session.workspace_id, ME)
            .into_iter()
            .filter(|c| c.kind == ConversationKind::Direct)
            .count();
        assert_eq!(directs, 5);
    }
}
