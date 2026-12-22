//! Google Drive. Several files in a folder can have the same name there.

use super::Remote;
use crate::sync::{
    Error, Result,
    config::Account,
    http::{self, Http, Reply},
    oauth::Session,
};
use reqwest::{Method, StatusCode, Url};
use serde::Deserialize;
use serde_json::json;
use std::collections::{HashMap, HashSet};

const API: &str = "https://www.googleapis.com/drive/v3";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const FOLDER: &str = "application/vnd.google-apps.folder";

pub struct Google {
    session: Session,
    folder: String,
    /// The ID of the folder, once it is connected.
    parent: String,
    /// The IDs of files that were uploaded just now. Searching may not find them yet.
    uploaded: HashMap<String, String>,
    /// The IDs of files whose content has been compared.
    downloaded: HashSet<String>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    files: Vec<Item>,
    next_page_token: Option<String>,
}

/// Who has logged in.
pub async fn account(http: &Http, token: &str) -> Result<Account> {
    #[derive(Deserialize)]
    struct About {
        user: User,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct User {
        permission_id: String,
        display_name: Option<String>,
        email_address: Option<String>,
    }
    let request = http
        .client
        .get(http.url(&format!("{API}/about")))
        .query(&[("fields", "user(permissionId,displayName,emailAddress)")])
        .bearer_auth(token);
    let user = http::ask(request).await?.json::<About>()?.user;
    Ok(Account {
        name: user.email_address.or(user.display_name).unwrap_or_default(),
        id: user.permission_id,
    })
}

impl Google {
    pub fn new(session: Session, folder: &str) -> Self {
        Self {
            session,
            folder: folder.into(),
            parent: String::new(),
            uploaded: HashMap::new(),
            downloaded: HashSet::new(),
        }
    }

    fn url(&self, path: &str) -> Url {
        self.session.http.url(&format!("{API}/{path}"))
    }

    /// The IDs of all files or folders with this name, in the given order.
    async fn search(
        &self,
        name: &str,
        parent: &str,
        kind: &str,
        order: &str,
    ) -> Result<Vec<String>> {
        let quoted = |text: &str| text.replace('\\', "\\\\").replace('\'', "\\'");
        let query = format!(
            "name = '{}' and '{}' in parents and mimeType {kind} '{FOLDER}' and trashed = false",
            quoted(name),
            quoted(parent)
        );
        let mut ids = Vec::new();
        let mut page = None;
        loop {
            let mut request = self
                .session
                .request(Method::GET, self.url("files"))
                .query(&[
                    ("q", &*query),
                    ("orderBy", order),
                    ("fields", "nextPageToken,files(id)"),
                ]);
            if let Some(page) = &page {
                request = request.query(&[("pageToken", page)]);
            }
            let found: Found = http::ask(request).await?.json()?;
            ids.extend(found.files.into_iter().map(|f| f.id));
            // Even an empty page may have a next one.
            page = found.next_page_token;
            if page.is_none() {
                return Ok(ids);
            }
        }
    }

    /// The newest comes first. It is the valid one if an old one could not be removed.
    async fn files(&self, name: &str) -> Result<Vec<String>> {
        let found = self.search(name, &self.parent, "!=", "modifiedTime desc");
        let mut ids = found.await?;
        if let Some(id) = self.uploaded.get(name) {
            ids.retain(|i| i != id);
            ids.insert(0, id.clone());
        }
        Ok(ids)
    }

    /// For ever, so it must not be a file that nobody has looked at.
    async fn delete(&self, id: &str) -> Result<()> {
        let url = self.url(&format!("files/{id}"));
        let reply = http::ask(self.session.request(Method::DELETE, url)).await?;
        if reply.status != StatusCode::NOT_FOUND {
            reply.success()?;
        }
        Ok(())
    }

    async fn change(&self, id: &str, change: serde_json::Value) -> Result<Reply> {
        let url = self.url(&format!("files/{id}"));
        let request = self.session.request(Method::PATCH, url).json(&change);
        http::ask(request).await?.success()
    }
}

impl Remote for Google {
    async fn connect(&mut self) -> Result<()> {
        self.session.connect().await?;
        let mut parent = "root".to_owned();
        for name in super::folders(&self.folder) {
            let mut found = self.search(name, &parent, "=", "createdTime").await?;
            parent = match found.len() {
                0 => return Err(Error::Folder),
                1 => found.remove(0),
                _ => return Err(Error::SeveralFolders(name.into())),
            };
        }
        self.parent = parent;
        Ok(())
    }

    fn trust(&mut self, _: &str) {}

    async fn download(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        let id = match self.uploaded.get(name) {
            Some(id) => id.clone(),
            None => match self.files(name).await?.into_iter().next() {
                Some(id) => id,
                None => return Ok(None),
            },
        };
        let url = self.url(&format!("files/{id}"));
        let request = self.session.request(Method::GET, url);
        let reply = http::transfer(request.query(&[("alt", "media")])).await?;
        if reply.status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let content = reply.success()?.body;
        self.downloaded.insert(id);
        Ok(Some(content))
    }

    /// Makes a new file. The short way to upload is limited to 5 MB.
    async fn upload(&mut self, name: &str, content: &[u8]) -> Result<()> {
        let url = self.session.http.url(UPLOAD);
        let request = self
            .session
            .request(Method::POST, url)
            .query(&[("uploadType", "resumable"), ("fields", "id")])
            .header("X-Upload-Content-Type", "application/octet-stream")
            .header("X-Upload-Content-Length", content.len())
            .json(&json!({"name": name, "parents": [self.parent]}));
        let reply = http::ask(request).await?.success()?;
        let place = reply.location().and_then(|l| Url::parse(l).ok());
        let place = place.ok_or_else(|| Error::Refused("no address for the upload".into()))?;
        // The address itself is the permission to upload.
        let request = self.session.http.client.put(place).body(content.to_vec());
        let item: Item = http::transfer(request).await?.json()?;
        self.uploaded.insert(name.into(), item.id);
        Ok(())
    }

    async fn remove(&mut self, name: &str) -> Result<()> {
        for id in self.files(name).await? {
            self.delete(&id).await?;
        }
        self.uploaded.remove(name);
        Ok(())
    }

    async fn replace(&mut self, from: &str, to: &str) -> Result<()> {
        let missing = || Error::Refused("the uploaded file has disappeared".into());
        let new = self.files(from).await?.into_iter().next();
        let new = new.ok_or_else(missing)?;
        let old = self.files(to).await?;
        self.change(&new, json!({"name": to})).await?;
        self.uploaded.remove(from);
        self.uploaded.insert(to.into(), new);
        // Others with the same name may have something that the user still needs. They get another
        // name, because older programs also find files in the trash and would compare them.
        let trash = json!({"name": super::old_name(to), "trashed": true});
        for id in old {
            // The new file is there already, and it is the one that counts.
            let _ = if self.downloaded.contains(&id) {
                self.delete(&id).await
            } else {
                self.change(&id, trash.clone()).await.map(|_| ())
            };
        }
        Ok(())
    }

    async fn close(&mut self) {}
}
