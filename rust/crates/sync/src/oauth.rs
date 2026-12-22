//! Logging in to Google and Microsoft with the browser of the user.
//!
//! The browser sends the result to a port that only this computer can reach. What is kept is a
//! token that gives access to the files, never the password. See RFC 8252 and RFC 7636.

use crate::{
    Config, Error, Method, Result,
    background::{self, Background},
    config::Account,
    http::{self, Http},
    remote::{google, onedrive},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{RequestBuilder, Url};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use std::{
    net::Ipv6Addr,
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    sync::mpsc,
};

/// Browsers open connections that they may never use.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REQUEST: usize = 64 * 1024;

const GOOGLE_SCOPE: &str = "https://www.googleapis.com/auth/drive";

/// How this program is known to a service. See `oauth/README.md`.
struct Client {
    id: String,
    /// Google gives one to desktop programs too, although they cannot keep it secret.
    secret: Option<String>,
}

/// How the program is known to the services, see `oauth/README.md` of the app. `None` where it is
/// not registered.
#[derive(Debug, Default, Clone)]
pub struct Clients {
    pub google_id: Option<String>,
    pub google_secret: Option<String>,
    pub microsoft_id: Option<String>,
}

static CLIENTS: OnceLock<Clients> = OnceLock::new();

/// Called once when the program starts. Without it, no service is available, except in tests with
/// a test server.
pub fn register(clients: Clients) {
    let _ = CLIENTS.set(clients);
}

struct Service {
    authorize: &'static str,
    token: &'static str,
    scope: &'static str,
    /// More parameters for the page where the user logs in.
    parameters: &'static [(&'static str, &'static str)],
    /// The name of this computer that the service accepts with any port.
    host: &'static str,
    client: Client,
}

/// `None` when this program was built without being registered at the service.
fn service(config: &Config, method: Method) -> Option<Service> {
    let clients = CLIENTS.get().cloned().unwrap_or_default();
    let client = |id: Option<String>, secret| {
        let is_test = config.test_server.is_some();
        let id = is_test.then(|| "test".into()).or(id)?;
        Some(Client { id, secret })
    };
    match method {
        Method::Google => Some(Service {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth",
            token: "https://oauth2.googleapis.com/token",
            // With `drive.file`, it could not see folders that the user has made on the website.
            scope: GOOGLE_SCOPE,
            // Without these, there is no new refresh token when the user has logged in before.
            parameters: &[
                ("access_type", "offline"),
                ("prompt", "select_account consent"),
            ],
            host: "127.0.0.1",
            client: client(clients.google_id, clients.google_secret)?,
        }),
        Method::OneDrive => Some(Service {
            authorize: "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize",
            token: "https://login.microsoftonline.com/consumers/oauth2/v2.0/token",
            scope: "offline_access Files.ReadWrite",
            parameters: &[("prompt", "select_account")],
            host: "localhost",
            client: client(clients.microsoft_id, None)?,
        }),
        Method::Off | Method::Ftp | Method::Sftp => None,
    }
}

/// Whether the user can log in to this service.
pub fn is_available(config: &Config, method: Method) -> bool {
    service(config, method).is_some()
}

#[derive(Debug)]
pub enum Event {
    /// Show this page to the user, in a real browser.
    Open(String),
    Done(Result<Login>),
}

#[derive(Debug)]
pub struct Login {
    pub account: Account,
    /// Keep it like a password.
    pub secret: String,
}

/// The last event is `Done`, unless it was cancelled by dropping the first value. The browser shows
/// `text` when it has sent the result.
pub fn login(
    config: &Config,
    method: Method,
    text: String,
) -> (Background, mpsc::UnboundedReceiver<Event>) {
    let (events, received) = mpsc::unbounded_channel();
    let (config, done) = (config.clone(), events.clone());
    let background = background::start(
        move || run(config, method, text, events),
        move |result| {
            let _ = done.send(Event::Done(result));
        },
    );
    (background, received)
}

async fn run(
    config: Config,
    method: Method,
    text: String,
    events: mpsc::UnboundedSender<Event>,
) -> Result<Login> {
    let http = Http::new(&config)?;
    let service = service(&config, method).ok_or_else(unavailable)?;
    let (listeners, port) = listen().await.map_err(Error::local)?;
    let redirect = format!("http://{}:{port}", service.host);
    let (verifier, state) = (random()?, random()?);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
    let mut page = http.url(service.authorize);
    page.query_pairs_mut()
        .append_pair("client_id", &service.client.id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", &redirect)
        .append_pair("scope", service.scope)
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .extend_pairs(service.parameters);
    let _ = events.send(Event::Open(page.into()));

    let code = wait_for_code(listeners, state, text).await?;
    let grant = [
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &redirect),
        ("code_verifier", &verifier),
    ];
    let tokens = request_tokens(&http, &service, &grant).await?;
    if !tokens.has_access(&service) {
        return Err(Error::Denied);
    }
    let missing = || Error::Refused("no refresh token".into());
    let secret = tokens.refresh_token.ok_or_else(missing)?;
    let account = match method {
        Method::OneDrive => onedrive::account(&http, &tokens.access_token).await?,
        _ => google::account(&http, &tokens.access_token).await?,
    };
    Ok(Login { account, secret })
}

fn unavailable() -> Error {
    Error::Refused("this program is not registered at the service".into())
}

/// 43 characters that nobody can guess.
fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(Error::local)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// `localhost` may mean either version of IP, so it uses the same port of both if it can.
async fn listen() -> std::io::Result<(Vec<TcpListener>, u16)> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let other = TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await;
    Ok(([listener].into_iter().chain(other.ok()).collect(), port))
}

struct Waiting {
    state: String,
    page: String,
    found: mpsc::UnboundedSender<Result<String>>,
}

async fn wait_for_code(listeners: Vec<TcpListener>, state: String, text: String) -> Result<String> {
    let (found, mut results) = mpsc::unbounded_channel();
    let page = format!(
        "<!DOCTYPE html><meta charset=\"utf-8\"><title>{text}</title>\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <p style=\"font: 18px sans-serif; text-align: center; margin: 4em 1em\">{text}</p>"
    );
    let waiting = Arc::new(Waiting { state, page, found });
    for listener in listeners {
        tokio::spawn(serve(listener, waiting.clone()));
    }
    results.recv().await.unwrap_or(Err(Error::Denied))
}

async fn serve(listener: TcpListener, waiting: Arc<Waiting>) {
    loop {
        match listener.accept().await {
            // All at the same time, because some of them never send anything.
            Ok((stream, _)) => {
                let waiting = waiting.clone();
                tokio::spawn(tokio::time::timeout(REQUEST_TIMEOUT, async move {
                    let _ = answer(stream, &waiting).await;
                }));
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}

async fn answer(mut stream: TcpStream, waiting: &Waiting) -> std::io::Result<()> {
    let mut request = Vec::new();
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        if stream.read_buf(&mut request).await? == 0 || request.len() > MAX_REQUEST {
            return Ok(());
        }
    }
    let result = result_of(&String::from_utf8_lossy(&request), &waiting.state);
    let (status, page) = match result {
        Some(_) => ("200 OK", &*waiting.page),
        None => ("404 Not Found", ""),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        page.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(page.as_bytes()).await?;
    stream.shutdown().await?;
    if let Some(result) = result {
        let _ = waiting.found.send(result);
    }
    Ok(())
}

/// The result that the service has sent through the browser. `None` for all other requests: the
/// browser also looks for an icon, and other pages must not be able to log in to their account.
fn result_of(request: &str, expected: &str) -> Option<Result<String>> {
    let path = request.strip_prefix("GET ")?.split(' ').next()?;
    let url = Url::parse(&format!("http://localhost{path}")).ok()?;
    let value = |name: &str| {
        let pair = url.query_pairs().find(|(key, _)| key == name);
        pair.map(|(_, value)| value.into_owned())
    };
    if url.path() != "/" || value("state")? != expected {
        return None;
    }
    if let Some(code) = value("code") {
        return Some(Ok(code));
    }
    let error = value("error")?;
    Some(Err(if error == "access_denied" {
        Error::Denied
    } else {
        Error::Refused(value("error_description").unwrap_or(error))
    }))
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
    /// What the user has allowed, separated by spaces.
    scope: Option<String>,
}

impl Tokens {
    /// Google lets users allow less than what was asked for, and older versions of this program
    /// have asked for less.
    fn has_access(&self, service: &Service) -> bool {
        let scope = self.scope.as_deref();
        service.scope != GOOGLE_SCOPE
            || scope.is_none_or(|s| s.split(' ').any(|s| s == GOOGLE_SCOPE))
    }
}

async fn request_tokens(http: &Http, service: &Service, grant: &[(&str, &str)]) -> Result<Tokens> {
    let mut form = grant.to_vec();
    form.push(("client_id", &service.client.id));
    let secret = service.client.secret.as_deref();
    form.extend(secret.map(|s| ("client_secret", s)));
    let request = http.client.post(http.url(service.token)).form(&form);
    http::ask(request).await?.json()
}

/// Makes requests in the name of the user.
pub struct Session {
    pub http: Http,
    service: Service,
    refresh_token: String,
    access_token: String,
    /// Microsoft replaces the token from time to time.
    renewed: Box<dyn Fn(String)>,
}

impl Session {
    pub fn new(config: &Config, secret: &str, renewed: impl Fn(String) + 'static) -> Result<Self> {
        Ok(Self {
            http: Http::new(config)?,
            service: service(config, config.method).ok_or_else(unavailable)?,
            refresh_token: secret.into(),
            access_token: String::new(),
            renewed: Box::new(renewed),
        })
    }

    /// The access lasts for an hour, so this is enough for one synchronization.
    pub async fn connect(&mut self) -> Result<()> {
        let grant = [
            ("grant_type", "refresh_token"),
            ("refresh_token", &*self.refresh_token),
        ];
        let tokens = request_tokens(&self.http, &self.service, &grant).await?;
        if !tokens.has_access(&self.service) {
            return Err(Error::LoggedOut);
        }
        self.access_token = tokens.access_token;
        if let Some(token) = tokens.refresh_token.filter(|t| *t != self.refresh_token) {
            self.refresh_token.clone_from(&token);
            (self.renewed)(token);
        }
        Ok(())
    }

    pub fn request(&self, method: reqwest::Method, url: Url) -> RequestBuilder {
        let request = self.http.client.request(method, url);
        request.bearer_auth(&self.access_token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepts_its_own_result() {
        let result = |path: &str| result_of(&format!("GET {path} HTTP/1.1\r\n\r\n"), "s");
        assert_eq!(result("/?state=s&code=4%2Fa").unwrap().unwrap(), "4/a");
        let denied = result("/?error=access_denied&state=s").unwrap();
        assert!(matches!(denied, Err(Error::Denied)));
        let refused = result("/?error=x&error_description=a+b&state=s").unwrap();
        assert!(matches!(refused, Err(Error::Refused(text)) if text == "a b"));
        for other in [
            "/",
            "/?code=a",
            "/?state=other&code=a",
            "/favicon.ico?state=s&code=a",
            "/?state=s",
        ] {
            assert!(result(other).is_none(), "{other}");
        }
        assert!(result_of("POST /?state=s&code=a HTTP/1.1\r\n\r\n", "s").is_none());
    }
}
