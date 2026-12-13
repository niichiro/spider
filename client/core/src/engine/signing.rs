//! The session: signing in and out, the tokens that keep it, and the
//! one way every call to the server goes while it stands.

use std::time::Duration;

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use crate::api::{Answer, Api, Failure, Reason};
use crate::error::Error;
use crate::model::{Member, SignInError, Timestamp};
use crate::session::{self, Session};
use crate::store::{account, conversation, member};
use crate::wire;

use super::stream::FromStream;
use super::view::{Open, View};
use super::{Change, Engine, Password, REFRESH_AHEAD, Refresh, SignedIn, Tell, open_cache};

impl Engine {
    pub(super) async fn sign_in(
        &mut self,
        workspace_id: String,
        email: String,
        password: Password,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let opened = match self
            .api
            .sign_in(&workspace_id, &email, password.expose())
            .await
        {
            Ok(opened) => opened,
            Err(failure) => {
                emit(Change::SignInFailed(self.sign_in_error(
                    &failure,
                    &workspace_id,
                    &email,
                )));
                return Ok(());
            }
        };
        // The answer is made of the member and their workspace; without
        // both there is nobody to sign in as.
        let (Some(member), Some(workspace)) = (opened.user, opened.workspace) else {
            emit(Change::SignInFailed(SignInError::Failed));
            return Ok(());
        };
        let session = Session {
            server: self.options.server.clone(),
            user_id: member.id.clone(),
            workspace_id: workspace.id.clone(),
            access_token: opened.access_token,
            access_expires_at_ms: u64::try_from(opened.access_expires_at_ms).unwrap_or(0),
            refresh_token: opened.refresh_token,
        };
        // The session file is for the next start. What cannot be written now
        // is mended by the next sign-in.
        if let Err(error) = session::save(&self.options.data_dir, &session) {
            tracing::error!(%error, "the session could not be kept");
        }
        let store = open_cache(&self.options.data_dir, &session)?;
        self.signed_in = Some(SignedIn { session, store });
        self.enter(Some((wire::member(&member), workspace.name)), events, emit)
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
        self.stop_stream();
        self.view = View::default();
        if let Some((me, workspace)) = &signed_in_as {
            self.cache_mut().write(|db| {
                member::put(db, me).and_then(|()| account::set_workspace_name(db, workspace))
            })?;
        }
        let (me, workspace, open, members, chats) = self.cache().read(|db| {
            let account = account::get(db)?;
            Ok::<_, rusqlite::Error>((
                member::get(db, &account.user_id)?,
                account.workspace_name,
                account.open_conversation_id,
                member::all(db)?,
                conversation::all(db)?,
            ))
        })?;
        let me = me.ok_or(Error::NoMember)?;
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
        if self.synched
            && let Some(token) = self.token()
            && let Err(failure) = self.api.clone().sign_out(token).await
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
        self.stop_stream();
        self.synched = false;
        // What never went is not the next session's to send.
        self.early.clear();
        self.retry = None;
        self.token_due = None;
        let Some(signed) = self.signed_in.take() else {
            return;
        };
        // The cache is closed before its file is taken away: Windows holds
        // on to a file that is open.
        let SignedIn { session, store } = signed;
        drop(store);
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
        let tokens = match self.api.refresh(&refresh_token).await {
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
        signed.session.access_expires_at_ms =
            u64::try_from(tokens.access_expires_at_ms).unwrap_or(0);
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
    pub(super) async fn call<T: Send>(
        &mut self,
        make: impl Fn(Api, String) -> Answer<T>,
    ) -> Result<T, Failure> {
        let Some(token) = self.token() else {
            return Err(Failure::SessionOver);
        };
        let refused = match make(self.api.clone(), token).await {
            Ok(answer) => return Ok(answer),
            // The access token died early, as after a restart of the server.
            Err(failure) if failure.reason() == Some(Reason::Unauthenticated) => failure,
            Err(failure) => return Err(failure),
        };
        let _ = refused;
        match self.refresh().await {
            Refresh::Renewed => {}
            Refresh::Over => return Err(Failure::SessionOver),
            Refresh::NotReached(failure) => return Err(failure),
        }
        let Some(token) = self.token() else {
            return Err(Failure::SessionOver);
        };
        make(self.api.clone(), token).await
    }

    /// Notes when the access token is to be renewed: before it dies, or now
    /// if it is about to.
    fn plan_token(&mut self) {
        self.token_due = self.signed_in.as_ref().and_then(|signed| {
            let left = signed
                .session
                .access_expires_at_ms
                .saturating_sub(Timestamp::now().as_millis());
            let until =
                Duration::from_millis(left.saturating_sub(REFRESH_AHEAD.as_millis() as u64));
            Instant::now().checked_add(until)
        });
    }
}
