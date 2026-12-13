//! The session: signing in and out, the tokens that keep it, and the
//! one way every call to the server goes while it stands.

use std::time::Duration;

use jiff::Timestamp;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use crate::error::Error;
use crate::model::{Member, SignInError};
use crate::port::{Cache, Change, Failure, Password, Reason, Remote};
use crate::session::{self, Session};

use super::stream::FromStream;
use super::view::{Open, View};
use super::{Engine, REFRESH_AHEAD, REFRESH_RETRY, Refresh, SignedIn, Tell, open_cache};

impl<R: Remote, C: Cache> Engine<R, C> {
    pub(super) async fn sign_in(
        &mut self,
        workspace_id: String,
        email: String,
        password: Password,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let let_in = match self
            .remote
            .sign_in(&workspace_id, &email, password.expose())
            .await
        {
            Ok(let_in) => let_in,
            Err(failure) => {
                emit(Change::SignInFailed(self.sign_in_error(
                    &failure,
                    &workspace_id,
                    &email,
                )));
                // The server went while the member sat at the sign-in: it is
                // looked for again, as when it was not there at the start.
                if failure.not_reached() {
                    self.link.away(emit);
                }
                return Ok(());
            }
        };
        let session = Session {
            server: self.options.server.clone(),
            user_id: let_in.me.id.clone(),
            workspace_id: let_in.workspace.id.clone(),
            access_token: let_in.tokens.access_token,
            access_expires_at: let_in.tokens.access_expires_at,
            refresh_token: let_in.tokens.refresh_token,
        };
        // The session file is for the next start. What cannot be written now
        // is mended by the next sign-in.
        if let Err(error) = session::save(&self.options.data_dir, &session) {
            tracing::error!(%error, "the session could not be kept");
        }
        let cache = open_cache(&self.options.data_dir, &session)?;
        self.signed_in = Some(SignedIn { session, cache });
        self.enter(Some((let_in.me, let_in.workspace.name)), events, emit)
    }

    /// Why the sign-in did not go through, as the sign-in screen says it.
    fn sign_in_error(&self, failure: &Failure, workspace_id: &str, email: &str) -> SignInError {
        if failure.not_reached() {
            return SignInError::Offline;
        }
        match failure.reason() {
            Some(Reason::InvalidCredentials) => SignInError::InvalidCredentials,
            Some(Reason::NotMember) => SignInError::NotMember {
                email: email.to_owned(),
                workspace: self
                    .workspaces
                    .iter()
                    .find(|workspace| workspace.id == workspace_id)
                    .map_or_else(
                        || workspace_id.to_owned(),
                        |workspace| workspace.name.clone(),
                    ),
            },
            Some(Reason::UnknownWorkspace) => SignInError::UnknownWorkspace,
            Some(Reason::InvalidEmail) => SignInError::InvalidEmail,
            Some(Reason::TooManyAttempts) => SignInError::TooManyAttempts,
            // Said what the client cannot tell apart.
            _ => SignInError::Failed,
        }
    }

    /// The session is open. The UI is put into the workspace as the cache
    /// holds it, and the stream is opened from where the cache stands.
    pub(super) fn enter(
        &mut self,
        signed_in_as: Option<(Member, String)>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.link.stops();
        self.view = View::default();
        if let Some((me, workspace)) = &signed_in_as {
            self.cache_mut().together(|cache| {
                cache.keep_member(me)?;
                cache.set_workspace_name(workspace)
            })?;
        }
        let (me, workspace, open, members, chats) = self.cache_mut().together(|cache| {
            let account = cache.account()?;
            // A cache made anew knows nobody, the member included: it knows
            // them by their id from now on, and the stream says the rest.
            let me = match cache.member(&account.user_id)? {
                Some(me) => me,
                None => {
                    let me = Member::by_id(&account.user_id);
                    cache.keep_member(&me)?;
                    me
                }
            };
            Ok((
                me,
                account.workspace_name,
                account.open_conversation_id,
                cache.members()?,
                cache.conversations()?,
            ))
        })?;
        emit(Change::SignedIn { me, workspace });
        emit(Change::MemberList(members));
        emit(Change::ConversationList(chats));
        if let Some(conversation_id) = open {
            self.view.open = Some(Open {
                conversation_id,
                thread_root_id: None,
            });
            self.show_log(emit)?;
        }
        self.plan_token();
        self.connect(events, emit)
    }

    pub(super) async fn sign_out(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if self.link.in_step()
            && let Some(token) = self.token()
            && let Err(failure) = self.remote.sign_out(&token).await
        {
            tracing::debug!(%failure, "the server was not told of the sign-out");
        }
        self.leave();
        self.view = View::default();
        emit(Change::SignedOut);
        self.look_for_server(emit).await
    }

    /// Ends the session where the client stands: the stream is closed, and
    /// the data folder forgets the session and the cache of the account.
    fn leave(&mut self) {
        self.link.stops();
        // What never went is not the next session's to send.
        self.early.clear();
        self.retry = None;
        self.token_due = None;
        let Some(signed) = self.signed_in.take() else {
            return;
        };
        // The cache is closed before its file is taken away: Windows holds
        // on to a file that is open.
        let SignedIn { session, cache } = signed;
        drop(cache);
        // What the folder keeps by mistake is mended by the next sign-in.
        if let Err(error) = session::clear(&self.options.data_dir)
            .and_then(|()| session.remove_cache(&self.options.data_dir))
        {
            tracing::error!(%error, "the data folder still knows the session");
        }
    }

    /// The session is over: the server would not keep it alive. The member
    /// is signed out, and told why.
    pub(super) fn expire(&mut self, emit: Tell<'_>) {
        tracing::info!("the session is over: the server would not keep it alive");
        self.leave();
        self.view = View::default();
        emit(Change::SignedOut);
        emit(Change::SignInFailed(SignInError::SessionExpired));
        emit(Change::Workspaces(self.workspaces.clone()));
    }

    /// Trades the refresh token in for a new pair of tokens.
    pub(super) async fn refresh(&mut self) -> Refresh {
        let Some(refresh_token) = self
            .signed_in
            .as_ref()
            .map(|signed| signed.session.refresh_token.clone())
        else {
            return Refresh::Over;
        };
        let tokens = match self.remote.refresh(&refresh_token).await {
            Ok(tokens) => tokens,
            Err(failure) => {
                return match failure.reason() {
                    Some(Reason::InvalidRefreshToken | Reason::Unauthenticated) => Refresh::Over,
                    _ => Refresh::NotReached(failure),
                };
            }
        };
        let Some(signed) = self.signed_in.as_mut() else {
            return Refresh::Over;
        };
        signed.session.access_token = tokens.access_token;
        signed.session.access_expires_at = tokens.access_expires_at;
        signed.session.refresh_token = tokens.refresh_token;
        // The file is for the next start, as at the sign-in.
        if let Err(error) = session::save(&self.options.data_dir, &signed.session) {
            tracing::error!(%error, "the renewed session could not be kept");
        }
        self.plan_token();
        Refresh::Renewed
    }

    /// Makes a call of the session, with its access token. A token the
    /// server refuses is renewed, and the call made once more.
    pub(super) async fn call<T, F>(&mut self, make: F) -> Result<T, Failure>
    where
        F: AsyncFn(&R, &str) -> Result<T, Failure>,
    {
        let Some(token) = self.token() else {
            return Err(Failure::SessionOver);
        };
        match make(&self.remote, &token).await {
            Ok(answer) => return Ok(answer),
            Err(failure) if failure.reason() != Some(Reason::Unauthenticated) => {
                return Err(failure);
            }
            // The access token died early, as after a restart of the server:
            // the session is renewed, and the call is made once more.
            Err(_) => {}
        }
        match self.refresh().await {
            Refresh::Renewed => {}
            Refresh::Over => return Err(Failure::SessionOver),
            Refresh::NotReached(failure) => return Err(failure),
        }
        let Some(token) = self.token() else {
            return Err(Failure::SessionOver);
        };
        make(&self.remote, &token).await
    }

    /// Notes when the access token is to be renewed: before it dies, or now
    /// if it is about to.
    fn plan_token(&mut self) {
        self.token_due = self.signed_in.as_ref().and_then(|signed| {
            // The clock says how long; the timer counts it. A token that
            // lives no longer than the head start would be due at once, and
            // at once again: it is left to die, and the first call that finds
            // it dead trades the session in (`Self::call`).
            let wait = signed.session.renew_in(Timestamp::now(), REFRESH_AHEAD);
            let wait = Duration::try_from(wait)
                .unwrap_or_default()
                .max(REFRESH_RETRY);
            Instant::now().checked_add(wait)
        });
    }
}
