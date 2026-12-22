//! A small imitation of Google Drive, OneDrive and their logins.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard},
    thread,
};

pub const FOLDER: &str = "application/vnd.google-apps.folder";

/// What happens when a file on OneDrive is renamed to a name that exists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Conflict {
    #[default]
    Replaces,
    Fails,
    Renames,
}

#[derive(Debug, Clone)]
pub struct File {
    pub id: String,
    pub name: String,
    pub parent: String,
    pub kind: String,
    pub content: Vec<u8>,
    pub trashed: bool,
}

#[derive(Default)]
pub struct State {
    /// On Google Drive, the newest at the end.
    pub files: Vec<File>,
    /// On OneDrive, by path. Folders have no content.
    pub items: BTreeMap<String, Option<Vec<u8>>>,
    pub conflict: Conflict,
    /// The recycle bin of OneDrive.
    pub recycled: Vec<String>,
    /// The user does not allow the access.
    pub denies: bool,
    /// The user only allows access to files that the program has made.
    pub limited: bool,
    /// Every login has expired.
    pub expired: bool,
    pub full: bool,
    /// Google does not find what has just been uploaded.
    pub lags: bool,
    /// Microsoft gives out a new token each time.
    pub token: usize,
    challenge: String,
    count: usize,
}

#[derive(Clone)]
pub struct Cloud {
    pub address: String,
    state: Arc<Mutex<State>>,
}

struct Request {
    method: String,
    url: Url,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct Answer {
    status: u16,
    location: Option<String>,
    body: Vec<u8>,
}

impl Answer {
    fn json(value: Value) -> Self {
        Self::status(200, value)
    }

    fn status(status: u16, value: Value) -> Self {
        Self {
            status,
            location: None,
            body: value.to_string().into_bytes(),
        }
    }

    fn redirect(status: u16, location: String) -> Self {
        Self {
            status,
            location: Some(location),
            body: Vec::new(),
        }
    }
}

impl Request {
    fn read(stream: &TcpStream, address: &str) -> Option<Self> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let mut parts = line.split(' ');
        let method = parts.next()?.to_owned();
        let url = Url::parse(&format!("{address}{}", parts.next()?)).ok()?;
        let mut headers = HashMap::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            let Some((name, value)) = line.trim_end().split_once(": ") else {
                break;
            };
            headers.insert(name.to_lowercase(), value.to_owned());
        }
        let length = headers.get("content-length").map(|l| l.parse().unwrap());
        let mut body = vec![0; length.unwrap_or(0)];
        reader.read_exact(&mut body).ok()?;
        Some(Self {
            method,
            url,
            headers,
            body,
        })
    }

    fn query(&self, name: &str) -> String {
        let pair = self.url.query_pairs().find(|(key, _)| key == name);
        pair.map(|(_, v)| v.into_owned()).unwrap_or_default()
    }

    fn form(&self) -> HashMap<String, String> {
        let query = std::str::from_utf8(&self.body).unwrap();
        let url = Url::parse(&format!("http://x/?{query}")).unwrap();
        url.query_pairs().into_owned().collect()
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

/// Opens a page like a browser, and returns what it shows in the end.
pub fn browse(address: &str) -> String {
    let url = Url::parse(address).unwrap();
    let place = (url.host_str().unwrap(), url.port().unwrap());
    let mut stream = TcpStream::connect(place).unwrap();
    let origin = url.origin().ascii_serialization();
    let target = &url.as_str()[origin.len()..];
    write!(stream, "GET {target} HTTP/1.1\r\nHost: {}\r\n\r\n", place.0).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    match answer.lines().find_map(|l| l.strip_prefix("Location: ")) {
        Some(next) => browse(next),
        None => answer,
    }
}

impl Cloud {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let cloud = Self {
            address: format!("http://{}", listener.local_addr().unwrap()),
            state: Arc::default(),
        };
        let server = cloud.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = server.clone();
                thread::spawn(move || server.serve(stream));
            }
        });
        cloud
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// The contents of the files with this name on Google Drive that are not in the trash.
    pub fn google(&self, name: &str) -> Vec<Vec<u8>> {
        let state = self.state();
        let files = state.files.iter().filter(|f| f.name == name && !f.trashed);
        files.map(|f| f.content.clone()).collect()
    }

    fn serve(&self, mut stream: TcpStream) {
        let Some(request) = Request::read(&stream, &self.address) else {
            return;
        };
        let answer = self.answer(&request);
        let location = answer.location.map(|l| format!("Location: {l}\r\n"));
        let head = format!(
            "HTTP/1.1 {} X\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n",
            answer.status,
            location.unwrap_or_default(),
            answer.body.len()
        );
        let _ = stream.write_all(&[head.as_bytes(), &answer.body].concat());
    }

    fn answer(&self, request: &Request) -> Answer {
        let path = request.url.path()[1..].to_owned();
        let (host, path) = path.split_once('/').unwrap();
        let mut state = self.state();
        match host {
            "accounts.google.com" | "login.microsoftonline.com" if path.ends_with("token") => {
                state.grant(request, "Microsoft")
            }
            "accounts.google.com" | "login.microsoftonline.com" => state.authorize(request),
            "oauth2.googleapis.com" => state.grant(request, "Google"),
            "session" => state.receive(path, request),
            "files" => Answer {
                status: 200,
                location: None,
                body: state.items[&decode(path)].clone().unwrap(),
            },
            _ if !state.allows(request) => Answer::status(
                401,
                json!({"error": {"code": "unauthenticated", "message": "x"}}),
            ),
            "www.googleapis.com" => state.google(path, request, &self.address),
            "graph.microsoft.com" => state.onedrive(path, request, &self.address),
            other => panic!("unexpected host {other}"),
        }
    }
}

fn decode(path: &str) -> String {
    // A query is the only thing that the library decodes, and these two are special there.
    let query = path.replace('+', "%2B").replace('&', "%26");
    let url = Url::parse(&format!("http://x/?p={query}")).unwrap();
    url.query_pairs().next().unwrap().1.into_owned()
}

fn error(status: u16, code: &str) -> Answer {
    Answer::status(status, json!({"error": {"code": code, "message": code}}))
}

impl State {
    fn id(&mut self) -> String {
        self.count += 1;
        format!("id{}", self.count)
    }

    fn allows(&self, request: &Request) -> bool {
        request
            .headers
            .get("authorization")
            .is_some_and(|a| a == "Bearer access")
    }

    fn authorize(&mut self, request: &Request) -> Answer {
        assert_eq!(request.query("client_id"), "test");
        assert_eq!(request.query("code_challenge_method"), "S256");
        self.challenge = request.query("code_challenge");
        let mut next = Url::parse(&request.query("redirect_uri")).unwrap();
        let result = if self.denies {
            ("error", "access_denied")
        } else {
            ("code", "a/code")
        };
        next.query_pairs_mut()
            .append_pair("state", &request.query("state"))
            .append_pair(result.0, result.1);
        Answer::redirect(302, next.into())
    }

    fn grant(&mut self, request: &Request, company: &str) -> Answer {
        let form = request.form();
        assert_eq!(form["client_id"], "test");
        let first = form["grant_type"] == "authorization_code";
        let valid = if first {
            let digest = Sha256::digest(&form["code_verifier"]);
            form["code"] == "a/code" && URL_SAFE_NO_PAD.encode(digest) == self.challenge
        } else {
            !self.expired && form["refresh_token"].starts_with(company)
        };
        if !valid {
            return Answer::status(400, json!({"error": "invalid_grant"}));
        }
        let mut tokens = json!({"access_token": "access", "expires_in": 3600});
        if company == "Google" {
            let end = if self.limited { ".file" } else { "" };
            tokens["scope"] = format!("https://www.googleapis.com/auth/drive{end}").into();
        }
        if first || company == "Microsoft" {
            self.token += 1;
            tokens["refresh_token"] = format!("{company} {}", self.token).into();
        }
        Answer::json(tokens)
    }

    fn google(&mut self, path: &str, request: &Request, address: &str) -> Answer {
        let id = path.rsplit('/').next().unwrap();
        match (&*request.method, path) {
            ("GET", "drive/v3/about") => Answer::json(json!({"user": {
                "permissionId": "7", "displayName": "Me", "emailAddress": "me@example.com",
            }})),
            ("GET", "drive/v3/files") => self.search(request),
            ("POST", "upload/drive/v3/files") => {
                if self.full {
                    let reason = json!([{"reason": "storageQuotaExceeded"}]);
                    let error = json!({"error": {"code": 403, "errors": reason}});
                    return Answer::status(403, error);
                }
                let file = request.json();
                let id = self.add(&file, Vec::new());
                // It does not exist before its content has arrived.
                self.files.last_mut().unwrap().trashed = true;
                Answer::redirect(200, format!("{address}/session/{id}"))
            }
            ("GET", _) => match self.files.iter().find(|f| f.id == id) {
                Some(file) => Answer {
                    status: 200,
                    location: None,
                    body: file.content.clone(),
                },
                None => error(404, "notFound"),
            },
            ("PATCH", _) => {
                let change = request.json();
                let file = self.files.iter_mut().find(|f| f.id == id).unwrap();
                if let Some(name) = change["name"].as_str() {
                    file.name = name.into();
                }
                file.trashed |= change["trashed"] == true;
                Answer::json(json!({"id": id}))
            }
            ("DELETE", _) => {
                self.files.retain(|f| f.id != id);
                Answer::status(204, Value::Null)
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    /// What a user can make on the website.
    pub fn add_folder(&mut self, name: &str, parent: &str) -> String {
        let folder = json!({"name": name, "parents": [parent], "mimeType": FOLDER});
        self.add(&folder, Vec::new())
    }

    pub fn add(&mut self, file: &Value, content: Vec<u8>) -> String {
        let id = self.id();
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        self.files.push(File {
            id: id.clone(),
            name: text(&file["name"]),
            parent: text(&file["parents"][0]),
            kind: text(&file["mimeType"]),
            content,
            trashed: false,
        });
        id
    }

    fn receive(&mut self, id: &str, request: &Request) -> Answer {
        let file = self.files.iter_mut().find(|f| f.id == id).unwrap();
        file.content.clone_from(&request.body);
        file.trashed = false;
        Answer::json(json!({"id": id}))
    }

    fn search(&self, request: &Request) -> Answer {
        // Real answers may be empty although there is another page.
        if request.query("pageToken").is_empty() {
            return Answer::json(json!({"files": [], "nextPageToken": "2"}));
        }
        let query = request.query("q");
        let name = query.strip_prefix("name = '").unwrap();
        let (name, rest) = name.split_once("' and '").unwrap();
        let name = name.replace("\\'", "'").replace("\\\\", "\\");
        let parent = rest.split('\'').next().unwrap();
        let folders = rest.contains("mimeType = ");
        assert!(rest.ends_with("and trashed = false"));
        let newest = self.files.last().map(|f| &f.id);
        let found = self.files.iter().filter(|f| {
            let hidden = self.lags && !folders && Some(&f.id) == newest;
            let matches = f.name == name && f.parent == parent && (f.kind == FOLDER) == folders;
            matches && !f.trashed && !hidden
        });
        let mut found: Vec<_> = found.map(|f| json!({"id": f.id})).collect();
        if request.query("orderBy") == "modifiedTime desc" {
            found.reverse();
        }
        Answer::json(json!({"files": found}))
    }

    fn onedrive(&mut self, path: &str, request: &Request, address: &str) -> Answer {
        let path = path.strip_prefix("v1.0/me/drive").unwrap();
        if path.is_empty() {
            let user = json!({"displayName": "Me", "email": "me@example.com"});
            return Answer::json(json!({"id": "drive", "owner": {"user": user}}));
        }
        if path == "/root" {
            return Answer::json(json!({"name": "root", "folder": {}}));
        }
        let path = path.strip_prefix("/root:/").unwrap();
        let (encoded, action) = path.rsplit_once(':').unwrap();
        let name = decode(encoded);
        let (folder, _) = name.rsplit_once('/').unwrap_or_default();
        match (&*request.method, action) {
            ("PUT", "/content") if self.full => error(507, "quotaLimitReached"),
            ("PUT", "/content") => {
                self.items.insert(name, Some(request.body.clone()));
                Answer::status(201, json!({}))
            }
            _ if !self.items.contains_key(&name) => error(404, "itemNotFound"),
            ("GET", "/content") => Answer::redirect(302, format!("{address}/files/{encoded}")),
            ("GET", "") => Answer::json(match &self.items[&name] {
                Some(_) => json!({"file": {}}),
                None => json!({"folder": {}}),
            }),
            ("DELETE", "") => {
                self.items.remove(&name);
                self.recycled.push(name);
                Answer::status(204, Value::Null)
            }
            ("PATCH", "") => {
                let mut to = request.json()["name"].as_str().unwrap().to_owned();
                let path = |name: &str| match folder {
                    "" => name.to_owned(),
                    folder => format!("{folder}/{name}"),
                };
                if self.items.contains_key(&path(&to)) {
                    let replace = request.query("@microsoft.graph.conflictBehavior") == "replace";
                    match self.conflict {
                        Conflict::Replaces if replace => {}
                        Conflict::Renames if replace => to = format!("{to} 1"),
                        _ => return error(409, "nameAlreadyExists"),
                    }
                }
                let content = self.items.remove(&name).unwrap();
                self.items.insert(path(&to), content);
                Answer::json(json!({"name": to}))
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
