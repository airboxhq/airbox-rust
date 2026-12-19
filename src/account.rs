//! The client for an account key (`abx_acct_`): read the account, list and create its workspaces and make their
//! connect links. Use `Airbox` for a workspace key.

use serde_json::{json, Value};

use crate::models::{
    Account, ConnectLink, ConnectLinkParams, CreatedWorkspace, WorkspaceDetail, WorkspaceState,
};
use crate::{encode_segment, to_value, Airbox, Error, IdempotentRequest, DEFAULT_BASE_URL};

/// The Airbox API with an account key. Make it with the key, then call its resources:
/// `account.workspaces().list()`.
#[derive(Clone, Debug)]
pub struct AirboxAccount {
    client: Airbox,
}

impl AirboxAccount {
    /// A client for your account key. `AIRBOX_BASE_URL` in the environment points it at another API address.
    ///
    /// # Panics
    ///
    /// Panics when the key is empty or is a workspace key (`abx_live_` or `abx_test_`). Use `Airbox` for a
    /// workspace key.
    pub fn new(api_key: impl Into<String>) -> Self {
        let base_url =
            std::env::var("AIRBOX_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());

        Self::with_base_url(api_key, base_url)
    }

    /// A client for another API address, such as a staging one.
    ///
    /// # Panics
    ///
    /// Panics when the key is empty or is a workspace key (`abx_live_` or `abx_test_`). Use `Airbox` for a
    /// workspace key.
    pub fn with_base_url(api_key: impl Into<String>, base_url: impl Into<String>) -> Self {
        Self::with_http_client(api_key, base_url, reqwest::Client::new())
    }

    /// A client on your own `reqwest::Client`, for custom timeouts, proxies or certificates.
    ///
    /// # Panics
    ///
    /// Panics when the key is empty or is a workspace key (`abx_live_` or `abx_test_`). Use `Airbox` for a
    /// workspace key.
    pub fn with_http_client(
        api_key: impl Into<String>,
        base_url: impl Into<String>,
        http: reqwest::Client,
    ) -> Self {
        let api_key = api_key.into();

        assert!(!api_key.is_empty(), "An account key is required.");
        assert!(
            !(api_key.starts_with("abx_live_") || api_key.starts_with("abx_test_")),
            "This is a workspace key (abx_live_ or abx_test_). Use Airbox for a workspace key, and AirboxAccount for an account key."
        );

        Self {
            client: Airbox::from_parts(api_key, base_url.into(), http),
        }
    }

    /// The account: its id, name, workspace count and webhook.
    pub async fn get(&self) -> Result<Account, Error> {
        self.client
            .request_as(reqwest::Method::GET, "/account", None)
            .await
    }

    /// Workspaces: list the account's workspaces, read one and make one.
    pub fn workspaces(&self) -> AccountWorkspaces<'_> {
        AccountWorkspaces {
            client: &self.client,
        }
    }

    /// Connect link: the connect link of one of the account's workspaces.
    pub fn connect_link(&self) -> AccountConnectLink<'_> {
        AccountConnectLink {
            client: &self.client,
        }
    }
}

/// The account's workspaces.
pub struct AccountWorkspaces<'a> {
    client: &'a Airbox,
}

impl<'a> AccountWorkspaces<'a> {
    /// Every workspace of the account.
    pub async fn list(&self) -> Result<Vec<WorkspaceState>, Error> {
        let data = self
            .client
            .request(reqwest::Method::GET, "/account/workspaces", None, None)
            .await?;

        Ok(
            serde_json::from_value(data.get("data").cloned().unwrap_or(Value::Null))
                .unwrap_or_default(),
        )
    }

    /// A workspace with its channels.
    pub async fn get(&self, id: &str) -> Result<WorkspaceDetail, Error> {
        let path = format!("/account/workspaces/{}", encode_segment(id));

        self.client
            .request_as(reqwest::Method::GET, &path, None)
            .await
    }

    /// Makes a workspace. The answer's `keys` hold its live and test key once, and are `None` in an idempotent
    /// replay of the same call, so save them from the first answer. Await it, or add an idempotency key first:
    /// the same key never makes two workspaces.
    pub fn create(self, name: &str) -> IdempotentRequest<'a, CreatedWorkspace> {
        IdempotentRequest::new(
            self.client,
            "/account/workspaces".to_string(),
            json!({ "name": name }),
        )
    }
}

/// The connect link of one of the account's workspaces. The params and the answer are the ones of
/// `Airbox::connect_link`.
pub struct AccountConnectLink<'a> {
    client: &'a Airbox,
}

impl<'a> AccountConnectLink<'a> {
    /// Makes the workspace's link and replaces the open one. Await it, or add an idempotency key first: the same
    /// key with the same body within 24 hours returns the first link.
    pub fn create(
        self,
        workspace_id: &str,
        params: ConnectLinkParams,
    ) -> IdempotentRequest<'a, ConnectLink> {
        IdempotentRequest::new(self.client, connect_link_path(workspace_id), to_value(&params))
    }

    /// The workspace's open link.
    pub async fn get(&self, workspace_id: &str) -> Result<ConnectLink, Error> {
        self.client
            .request_as(reqwest::Method::GET, &connect_link_path(workspace_id), None)
            .await
    }

    /// Closes the workspace's open link. The API answers with nothing.
    pub async fn revoke(&self, workspace_id: &str) -> Result<(), Error> {
        self.client
            .request(
                reqwest::Method::DELETE,
                &connect_link_path(workspace_id),
                None,
                None,
            )
            .await?;

        Ok(())
    }
}

fn connect_link_path(workspace_id: &str) -> String {
    format!("/account/workspaces/{}/connect_link", encode_segment(workspace_id))
}
