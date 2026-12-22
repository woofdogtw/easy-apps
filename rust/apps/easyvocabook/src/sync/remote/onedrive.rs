//! The personal OneDrive, through Microsoft Graph.

use super::Remote;
use crate::sync::{
    Error, Result,
    config::Account,
    http::{self, Http, Reply},
    oauth::Session,
};
use reqwest::{Method, StatusCode, Url};
use serde::Deserialize;
use serde_json::{Value, json};

const DRIVE: &str = "https://graph.microsoft.com/v1.0/me/drive";
const CONFLICT: &str = "@microsoft.graph.conflictBehavior";

pub struct OneDrive {
    session: Session,
    folder: String,
}

/// Who has logged in. There is one drive for each account.
pub async fn account(http: &Http, token: &str) -> Result<Account> {
    #[derive(Deserialize)]
    struct Drive {
        id: String,
        #[serde(default)]
        owner: Value,
    }
    let request = http
        .client
        .get(http.url(DRIVE))
        .query(&[("$select", "id,owner")])
        .bearer_auth(token);
    let Drive { id, owner } = http::ask(request).await?.json()?;
    let user = &owner["user"];
    let name = user["email"].as_str().or(user["displayName"].as_str());
    let name = name.unwrap_or(&id).to_owned();
    Ok(Account { id, name })
}

impl OneDrive {
    pub fn new(session: Session, folder: &str) -> Self {
        Self {
            session,
            folder: folder.into(),
        }
    }

    /// The address of a file, or of the folder itself if the name is empty. Files are found by
    /// their path, which stands between two colons.
    fn url(&self, name: &str, action: &str) -> Url {
        let mut path: Vec<_> = super::folders(&self.folder).collect();
        path.extend(Some(name).filter(|n| !n.is_empty()));
        let mut url = self.session.http.url(DRIVE);
        let Some(last) = path.pop() else {
            url.path_segments_mut().expect("has a host").push("root");
            return url;
        };
        let end = format!("{last}:");
        url.path_segments_mut()
            .expect("has a host")
            .push("root:")
            .extend(path)
            .push(&end)
            .extend(Some(action).filter(|a| !a.is_empty()));
        url
    }

    /// Returns the name that the file has afterwards.
    async fn rename(&self, from: &str, to: &str, conflict: &str) -> Result<Option<String>> {
        let request = self
            .session
            .request(Method::PATCH, self.url(from, ""))
            .query(&[(CONFLICT, conflict)])
            .json(&json!({"name": to}));
        let reply = http::ask(request).await?;
        if reply.status == StatusCode::CONFLICT {
            return Ok(None);
        }
        let item: Value = reply.json()?;
        Ok(item["name"].as_str().map(Into::into))
    }
}

impl Remote for OneDrive {
    async fn connect(&mut self) -> Result<()> {
        self.session.connect().await?;
        let request = self.session.request(Method::GET, self.url("", ""));
        let reply: Reply = http::ask(request).await?;
        if reply.status == StatusCode::NOT_FOUND {
            return Err(Error::Folder);
        }
        let item: Value = reply.json()?;
        if item["folder"].is_object() {
            Ok(())
        } else {
            Err(Error::Folder)
        }
    }

    fn trust(&mut self, _: &str) {}

    async fn download(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        let url = self.url(name, "content");
        let reply = http::transfer(self.session.request(Method::GET, url)).await?;
        if reply.status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Ok(Some(reply.success()?.body))
    }

    /// Up to 250 MB.
    async fn upload(&mut self, name: &str, content: &[u8]) -> Result<()> {
        let request = self
            .session
            .request(Method::PUT, self.url(name, "content"))
            .header("Content-Type", "application/octet-stream")
            .body(content.to_vec());
        http::transfer(request).await?.success()?;
        Ok(())
    }

    /// Into the recycle bin. Files are found by their path, so it does not matter what is there.
    async fn remove(&mut self, name: &str) -> Result<()> {
        let request = self.session.request(Method::DELETE, self.url(name, ""));
        let reply = http::ask(request).await?;
        if reply.status != StatusCode::NOT_FOUND {
            reply.success()?;
        }
        Ok(())
    }

    async fn replace(&mut self, from: &str, to: &str) -> Result<()> {
        // It is not documented whether renaming can replace a file. So this looks at what has
        // become of it: the service may also have refused, or chosen another name.
        let from = match self.rename(from, to, "replace").await? {
            Some(name) if name == to => return Ok(()),
            Some(name) => name,
            None => from.into(),
        };
        self.remove(to).await?;
        match self.rename(&from, to, "fail").await? {
            Some(_) => Ok(()),
            None => Err(Error::Refused(format!("{to} exists already"))),
        }
    }

    async fn close(&mut self) {}
}
