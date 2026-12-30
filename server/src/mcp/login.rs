//! The login of the user to an MCP server (OAuth), and what is kept of it.
//!
//! The browser goes to the login page of the server and comes back to the page of Fennec, which hands over the
//! address it came back to. Without anything given by the user, Fennec registers at the server by itself.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use axum::extract::Query;
use axum::http::Uri;
use fennec_core::mcp::{Client, Reach, Server};
use rmcp::transport::auth::{
    AuthError, AuthorizationManager, CredentialStore, OAuthClientConfig, StoredCredentials,
};
use serde::{Deserialize, Serialize};
use serde_json::{from_value, to_value};

use crate::error::{ApiError, Result};
use crate::kept::Kept;
use crate::mcp::link::told;

/// The name Fennec registers under.
const NAME: &str = "Fennec";

/// What is kept of a login, in the settings of its server.
#[derive(Serialize, Deserialize)]
struct Pass {
    /// The secret of Fennec there, when it has one: the tokens cannot be renewed without it.
    secret: Option<String>,
    /// The tokens.
    held: StoredCredentials,
}

/// Keeps the login to one server, for as long as this server is there and at the same address.
pub struct Keeper {
    /// The settings.
    kept: Arc<Kept<Vec<Server>>>,
    /// The name of the server.
    name: String,
    /// Its address.
    url: String,
    /// The secret of Fennec there.
    secret: Option<String>,
}

impl Keeper {
    /// For a server at an address.
    pub fn new(kept: Arc<Kept<Vec<Server>>>, name: &str, url: &str) -> Self {
        Self {
            kept,
            name: name.into(),
            url: url.into(),
            secret: None,
        }
    }

    /// Whether this is the server it is for.
    fn is_for(&self, server: &Server) -> bool {
        let here = matches!(&server.reach, Reach::Http { url, .. } if *url == self.url);
        here && server.name == self.name
    }

    /// What is kept.
    fn pass(&self) -> Option<Pass> {
        let servers = self.kept.read();
        let server = servers.into_iter().find(|one| self.is_for(one))?;
        from_value(server.pass?).ok()
    }

    /// Keeps something else, `None` for nothing.
    fn keep(&self, pass: Option<&Pass>) -> std::result::Result<(), AuthError> {
        let failed = |why: String| AuthError::CredentialStoreError(why);
        let pass = pass.map(to_value).transpose();
        let pass = pass.map_err(|error| failed(error.to_string()))?;
        let change = |servers: &mut Vec<Server>| {
            let server = servers.iter_mut().find(|one| self.is_for(one));
            let gone = || ApiError::missing(format!("{} is not there any more", self.name));
            server.ok_or_else(gone)?.pass = pass;
            Ok(())
        };
        self.kept
            .change(change)
            .map_err(|error| failed(error.message))
    }
}

#[async_trait]
impl CredentialStore for Keeper {
    async fn load(&self) -> std::result::Result<Option<StoredCredentials>, AuthError> {
        Ok(self.pass().map(|pass| pass.held))
    }

    async fn save(&self, held: StoredCredentials) -> std::result::Result<(), AuthError> {
        let secret = self.secret.clone();
        self.keep(Some(&Pass { secret, held }))
    }

    async fn clear(&self) -> std::result::Result<(), AuthError> {
        self.keep(None)
    }
}

/// What presents the login of the user to a server, and renews it. `None` when there is none.
pub async fn resume(
    mut keeper: Keeper,
) -> std::result::Result<Option<AuthorizationManager>, AuthError> {
    let Some(Pass { secret, held }) = keeper.pass() else {
        return Ok(None);
    };
    let url = keeper.url.clone();
    keeper.secret.clone_from(&secret);
    let mut manager = AuthorizationManager::new_allowing_private_addresses(url.as_str()).await?;
    manager.set_credential_store(keeper);
    if !manager.initialize_from_store().await? {
        return Ok(None);
    }
    if let Some(secret) = secret {
        // What was just read back knows the id only. The address to come back to is of no use to renew.
        let client = OAuthClientConfig::new(held.client_id, url).with_client_secret(secret);
        manager.configure_client(client)?;
    }
    Ok(Some(manager))
}

/// A login that was started: the user is on the page of the server.
pub struct Waiting {
    /// The server.
    pub name: String,
    /// What the browser comes back with, so that no other login can end this one.
    pub state: String,
    /// The page to log in on.
    pub page: String,
    /// Who ends it.
    manager: AuthorizationManager,
}

impl Waiting {
    /// Starts one. The browser will come back to `back`. The error is for the user.
    pub async fn start(
        mut keeper: Keeper,
        client: &Client,
        back: &str,
    ) -> std::result::Result<Self, String> {
        let said = |error: AuthError| told(&error);
        let name = keeper.name.clone();
        let manager = AuthorizationManager::new_allowing_private_addresses(keeper.url.as_str());
        let mut manager = manager.await.map_err(said)?;
        let found = manager.resolve_metadata().await.map_err(said)?;
        manager.set_metadata(found.metadata);
        let scopes = match client.scopes.as_slice() {
            [] => manager.select_initial_scopes(&[]).await,
            given => given.to_vec(),
        };
        let scopes: Vec<&str> = scopes.iter().map(String::as_str).collect();
        if client.id.is_empty() {
            let ours = manager.register_client(NAME, back, &scopes).await;
            let ours = ours.map_err(|error| {
                format!(
                    "{name} does not let Fennec register by itself. Edit it to give a client ID of yours, made there \
                     with {back} as redirect address. ({})",
                    told(&error)
                )
            })?;
            keeper.secret = ours.client_secret;
        } else {
            let mut ours = OAuthClientConfig::new(client.id.as_str(), back);
            if !client.secret.is_empty() {
                keeper.secret = Some(client.secret.clone());
                ours = ours.with_client_secret(client.secret.as_str());
            }
            manager.configure_client(ours).map_err(said)?;
        }
        manager.set_credential_store(keeper);
        let page = manager.get_authorization_url(&scopes).await.map_err(said)?;
        let state = asked(&page).and_then(|mut asked| asked.remove("state"));
        let web = page.starts_with("https://") || page.starts_with("http://");
        let Some(state) = state.filter(|_| web) else {
            return Err(format!("{name} gives no login page that can be opened"));
        };
        Ok(Self {
            name,
            state,
            page,
            manager,
        })
    }

    /// Ends it with what the browser came back with. The error is for the user.
    pub async fn finish(&self, came: &Came) -> std::result::Result<(), String> {
        let name = &self.name;
        let Some(code) = &came.code else {
            return Err(format!("{name} did not log you in: {}", came.refusal));
        };
        let done = self.manager.exchange_code_for_token_with_issuer(
            code,
            &self.state,
            came.issuer.as_deref(),
        );
        let done = done.await;
        done.map(drop)
            .map_err(|error| format!("{name} did not log you in: {}", told(&error)))
    }
}

/// What the browser came back with.
pub struct Came {
    /// Which login it is about.
    pub state: String,
    /// What the tokens are asked with. `None` when it was refused.
    code: Option<String>,
    /// Who gives it.
    issuer: Option<String>,
    /// Why it was refused.
    refusal: String,
}

impl Came {
    /// Reads the address the browser came back to.
    pub fn read(address: &str) -> Result<Self> {
        let mut asked = asked(address).unwrap_or_default();
        let mut take = |name: &str| asked.remove(name);
        let refusal = [take("error"), take("error_description")];
        let refusal: Vec<String> = refusal.into_iter().flatten().collect();
        let state = take("state").ok_or_else(|| ApiError::invalid("This is not a login"))?;
        Ok(Self {
            state,
            code: take("code"),
            issuer: take("iss"),
            refusal: refusal.join(", "),
        })
    }
}

/// The page of Fennec the browser comes back to, from where this page is. Only on this machine.
pub fn back(origin: &str) -> Result<String> {
    let read: Option<Uri> = origin.parse().ok();
    let own = read.filter(|uri| {
        let here = matches!(uri.host(), Some("127.0.0.1" | "localhost"));
        here && uri.scheme_str() == Some("http") && uri.path() == "/" && uri.query().is_none()
    });
    let own = own.and_then(|uri| uri.authority().map(|own| format!("http://{own}/")));
    own.ok_or_else(|| ApiError::invalid("A login only comes back to a page of this machine"))
}

/// What an address asks, by name.
fn asked(address: &str) -> Option<HashMap<String, String>> {
    let uri: Uri = address.parse().ok()?;
    Query::try_from_uri(&uri).ok().map(|Query(asked)| asked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_only_comes_back_here() {
        assert_eq!(
            back("http://127.0.0.1:4780").unwrap(),
            "http://127.0.0.1:4780/"
        );
        assert_eq!(
            back("http://localhost:5173").unwrap(),
            "http://localhost:5173/"
        );
        for bad in [
            "",
            "https://evil.example",
            "http://localhost.evil.example",
            "http://localhost@evil.example",
            "http://localhost:1/x",
            "http://0a1b2c3d.localhost:4780",
        ] {
            assert!(back(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn what_the_browser_comes_back_with_is_read() {
        let came = Came::read("http://localhost:1/?code=a%2Fb&state=s&iss=http://i").unwrap();
        assert_eq!(
            (came.state.as_str(), came.code.as_deref()),
            ("s", Some("a/b"))
        );
        assert_eq!(came.issuer.as_deref(), Some("http://i"));
        let no = "http://localhost:1/?error=access_denied&error_description=Not+you&state=s";
        let came = Came::read(no).unwrap();
        assert_eq!(came.refusal, "access_denied, Not you");
        assert!(came.code.is_none());
        assert!(Came::read("http://localhost:1/?code=a").is_err());
    }
}
