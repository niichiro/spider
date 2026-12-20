use super::support::{
    GENERAL, LENA, ME, RANDOM, TIMUR, chat_ops, mine_got, opened, signed_in, until_shown,
};
use spider_core::{Command, MessageRow, RowOp, model::Delivery};

fn ids_of(rows: &[MessageRow]) -> Vec<&str> {
    rows.iter().map(|row| row.id.as_str()).collect()
}

fn texts(rows: &[MessageRow]) -> Vec<&str> {
    rows.iter().map(|row| row.text.as_str()).collect()
}

#[tokio::test]
async fn messages_one_after_another_by_the_same_member_are_folded_into_the_first() {
    let mut signed = signed_in().await;
    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    let chat = opened(&mut signed.core).await;
    assert_eq!(chat.conversation_id, RANDOM);
    let at = chat.rows.len();
    for (who, text) in [(LENA, "First"), (LENA, "Second"), (TIMUR, "Third")] {
        signed
            .app
            .with_world(|world| world.answer(who, RANDOM, "", text.into()).expect("posted"));
    }
    until_shown(&mut signed.core, |shown| shown.chat.len() == at + 3).await;
    let came = &signed.core.on_screen.chat[at..];
    assert_eq!(texts(came), ["First", "Second", "Third"]);
    assert!(
        came[1].compact,
        "hers, right after hers: folded into the first"
    );
    assert!(
        !came[2].compact,
        "another member's stands under its own name"
    );
}

#[tokio::test]
async fn only_the_rows_that_came_out_different_are_told_of() {
    let mut signed = signed_in().await;
    signed.app.with_world(|world| {
        world
            .answer(LENA, GENERAL, "", "One".into())
            .expect("posted")
    });
    // One message came: one row is put in, and the others are not spoken of.
    let ops = chat_ops(&mut signed.core).await;
    assert_eq!(ops.len(), 1, "{ops:?}");
    let RowOp::Insert { row: one, .. } = &ops[0] else {
        panic!("the message is put in: {ops:?}")
    };
    assert_eq!(one.text, "One");

    // A reaction of the member's on it: that row is set anew, and no other.
    signed.core.ask(Command::ToggleReaction {
        message_id: one.id.clone(),
        emoji: ":tada:".into(),
    });
    let ops = chat_ops(&mut signed.core).await;
    assert_eq!(ops.len(), 1, "{ops:?}");
    assert!(
        matches!(
            &ops[0],
            RowOp::Set { row, .. }
                if row.id == one.id
                    && row.reactions.iter().any(|reaction| reaction.emoji == ":tada:" && reaction.mine)
        ),
        "{ops:?}"
    );

    // She writes again: the new row is put in; the one before it stood as it did, and is not spoken of.
    signed.app.with_world(|world| {
        world
            .answer(LENA, GENERAL, "", "Two".into())
            .expect("posted")
    });
    let ops = chat_ops(&mut signed.core).await;
    assert_eq!(ops.len(), 1, "{ops:?}");
    assert!(
        matches!(&ops[0], RowOp::Insert { row, .. } if row.text == "Two"),
        "{ops:?}"
    );
}

#[tokio::test]
async fn what_follows_a_message_that_went_is_looked_at_again() {
    let mut signed = signed_in().await;
    // The member is taken out of the chat behind the client's back: what they write there is not taken.
    signed.app.with_world(|world| {
        for chat in world
            .conversations
            .iter_mut()
            .filter(|chat| chat.id == GENERAL)
        {
            chat.member_ids.retain(|member| member != ME);
        }
    });
    let from = signed.core.on_screen.chat.len();
    let mut refused = Vec::new();
    for text in ["First try", "Second try"] {
        signed.core.ask(Command::Send {
            conversation_id: GENERAL.into(),
            thread_root_id: None,
            text: text.into(),
        });
        refused.push(mine_got(&mut signed.core, Delivery::Failed).await);
    }
    let [first, second] = [refused[0].clone(), refused[1].clone()];
    // Both are the member's own, one right after the other: the second is folded into the first.
    assert!(second.compact, "{second:?}");
    assert_eq!(
        ids_of(&signed.core.on_screen.chat[from..]),
        [first.id.as_str(), second.id.as_str()]
    );

    // The first is dropped: the second follows whoever wrote before it now, and stands on its own.
    signed.core.ask(Command::Discard {
        message_id: first.id.clone(),
    });
    let ops = chat_ops(&mut signed.core).await;
    assert_eq!(ops.len(), 2, "{ops:?}");
    assert!(
        matches!(&ops[0], RowOp::Remove { at } if *at == from),
        "{ops:?}"
    );
    assert!(
        matches!(
            &ops[1],
            RowOp::Set { at: row_at, row }
                if *row_at == from && row.id == second.id && !row.compact
        ),
        "{ops:?}"
    );
    assert_eq!(
        ids_of(&signed.core.on_screen.chat[from..]),
        [second.id.as_str()]
    );
}
