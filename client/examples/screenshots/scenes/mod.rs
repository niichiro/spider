mod composer;
mod delivery;
mod kit;
mod scroll;
mod tour;

use crate::{Point, Region, Scene};

pub(super) const WORKSPACE: &str = "artek-2026";

// In the WIDE window while #general is open on its own and scrolled to the end.
/// Somewhere on the text of the last message of the chat, a folded one.
pub(super) const LAST_MESSAGE: Point = (520.0, 660.0);
/// The "Add reaction" button of the toolbar that shows up in that message.
pub(super) const TOOLBAR_REACTION: Point = (1180.0, 658.0);
/// The "Discard" button ahead of the two the toolbar of a message that was
/// not sent has as well. Its row is found on the picture, so only `x` is fixed.
pub(super) const TOOLBAR_DISCARD_X: f32 = 1152.0;
/// The top of the toolbar: the icon of its first button.
pub(super) const TOOLBAR_EDGE: Region = (1170, 646, 50, 8);
/// A strip of the composer that the reaction picker covers when it is open.
pub(super) const PICKER_AREA: Region = (1100, 714, 100, 12);
/// The first emoji of the picker, and the emoji on it.
pub(super) const PICKER_FIRST_EMOJI: Point = (1046.0, 724.0);
pub(super) const FIRST_EMOJI: &str = "👍";
/// A neutral spot to park the pointer: the header of the chat.
pub(super) const HEADER: Point = (700.0, 25.0);

// In the WIDE window with a profile over the right of it, alone or on top of a thread.
/// The avatar of the profile.
pub(super) const PROFILE_AVATAR: Point = (976.0, 105.0);
/// The profile under its fields: bare background inside its scroll area.
pub(super) const PROFILE_EMPTY: Point = (1100.0, 600.0);
/// The chat, clear of the profile's shadow and of the scrollbar.
pub(super) const CHAT: Region = (300, 60, 590, 616);
/// Two lines of a mouse wheel, at the 60 logical pixels a line the platform backend reports.
pub(super) const WHEEL_STEP: f32 = 2.0 * 60.0;

// In the WIDE window while #general is open on its own, for the list of names `@` opens.
/// Somewhere in the text of the composer; the same spot in the composer of the thread panel.
pub(super) const COMPOSER: Point = (600.0, 740.0);
pub(super) const THREAD_COMPOSER: Point = (1060.0, 740.0);
/// The list with all of #general in it: nine names, six in view. Its first row and its band.
pub(super) const MENTION_FIRST_ROW: Region = (254, 502, 274, 28);
pub(super) const MENTION_LIST: Region = (252, 497, 278, 210);
/// The list with its last name in view: the sixth row is the last one.
pub(super) const MENTION_LAST_ROW: Region = (254, 672, 274, 28);
/// The list narrowed down to Lena: one row hanging over the composer.
pub(super) const MENTION_ONE_ROW: Region = (252, 669, 278, 38);
/// Lena's row in the list over the composer of the thread panel: the second one.
pub(super) const THREAD_ROW_LENA: Point = (1060.0, 550.0);
/// The text of a message folded under the last one of the chat.
pub(super) const SENT_TEXT: Region = (302, 656, 200, 16);
pub(super) const SENT_TEXT_START: Point = (303.0, 663.0);
pub(super) const SENT_TEXT_END: Point = (440.0, 663.0);
/// The text of the reply the tool adds to the thread, folded under the last
/// seeded one; the thread is short, so it is not at the bottom.
pub(super) const THREAD_SENT_TEXT: Region = (981, 458, 90, 14);
/// The email on a profile that lies over the chat alone.
pub(super) const EMAIL: Region = (980, 531, 140, 17);
pub(super) const EMAIL_START: Point = (982.0, 539.0);
pub(super) const EMAIL_END: Point = (1112.0, 539.0);

/// Avatar tints from the seed data.
pub(super) const PAVEL_TINT: u32 = 0x4ec0d4;
pub(super) const LENA_TINT: u32 = 0xe8a33d;
pub(super) const ILYA_TINT: u32 = 0x2b689c;
/// `#1264a3`, the accent of the theme: the color of a mention; and the row
/// the highlight is on, `accent-soft`.
pub(super) const ACCENT: u32 = 0x1264a3;
pub(super) const HIGHLIGHT: u32 = 0xe8f5fa;
/// The accent at 30% over white: the background of selected text.
pub(super) const SELECTION: u32 = 0xb8d0e3;
/// White: the badges of the sidebar.
pub(super) const WHITE: u32 = 0xffffff;
/// `#e01e5a`, the danger of the theme: the sign of a message that was not sent.
pub(super) const DANGER: u32 = 0xe01e5a;

// In the WIDE window while a chat is open on its own: what the backend does on its own.
/// The right edge of the chat from below the date rule on: where the status of my own messages sits.
pub(super) const STATUS_EDGE: Region = (1240, 84, 22, 600);
/// The whole of the chat below the date rule.
pub(super) const CHAT_AREA: Region = (0, 84, 1280, 600);
/// The line of who is typing, under the chat at its left. Nothing
/// else is ever written there.
pub(super) const TYPING_NOTICE: Region = (252, 682, 160, 17);
/// The badge of the unread reply under the last message of #eng.
pub(super) const THREAD_BADGE: Region = (496, 348, 98, 20);
/// The badge of the direct chat with Lena, the first of the list.
pub(super) const LENA_BADGE: Region = (198, 316, 22, 17);

// In the WIDE window while a chat is open on its own, with more in it than the
// screen shows.
/// The middle of the chat: the wheel over it moves the chat.
pub(super) const CHAT_MIDDLE: Point = (600.0, 400.0);
/// The chat under its first row and the line of what is being loaded: the row
/// itself may fold into the page that comes before it.
pub(super) const CHAT_UNDER_TOP: Region = (300, 160, 590, 516);
/// The "New messages" chip, bottom right of the chat, clear of the column the
/// status of my own messages is in. The thread panel has no such chip.
pub(super) const JUMP_CHIP: Region = (1118, 634, 114, 30);
pub(super) const JUMP_CHIP_MID: Point = (1190.0, 649.0);

// In the WIDE window while a thread is open on its own.
/// The replies of the thread, clear of the chip, of the time labels and of the
/// scrollbar.
pub(super) const THREAD_LIST: Region = (930, 60, 190, 616);
/// The replies under the root message, its band and the first of them, which
/// may fold into the page that comes before it.
pub(super) const THREAD_LIST_UNDER_TOP: Region = (930, 330, 190, 346);
/// The middle of the replies: the wheel over it moves the thread.
pub(super) const THREAD_MIDDLE: Point = (1080.0, 300.0);

pub fn all() -> Vec<Scene> {
    let mut scenes = tour::scenes();
    scenes.extend(composer::scenes());
    scenes.extend(delivery::scenes());
    scenes.extend(scroll::scenes());
    scenes
}
