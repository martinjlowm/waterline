//! Google sign-in and the Calendar API, called from the browser with the person's own token.

use crate::browser::now_ms;
use crate::store::{Person, Token};
use garden::calendar::{
    CalendarEntry, Event, KIND_KEY, KIND_VISIT, NewCalendar, Page, StoredEvent, own_calendar,
};
use gloo_net::http::{Method, Request, RequestBuilder, Response};
use gloo_timers::future::TimeoutFuture;
use js_sys::{Function, Object, Promise};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

/// `calendar.app.created` reaches only calendars this app made. The read-only list scope
/// is what finds that calendar again after the browser is cleared.
const SCOPES: [&str; 5] = [
    "openid",
    "email",
    "profile",
    "https://www.googleapis.com/auth/calendar.app.created",
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
];
const CALENDAR_SCOPES: std::ops::Range<usize> = 3..5;

const CALENDAR_API: &str = "https://www.googleapis.com/calendar/v3";
const USER_INFO: &str = "https://openidconnect.googleapis.com/v1/userinfo";
/// Treats a token as expired early, so that it cannot expire during a sync.
const EXPIRY_MARGIN_MS: f64 = 60_000.0;
const RETRIES_MAX: u32 = 4;

pub fn client_id() -> Option<&'static str> {
    option_env!("WATERLINE_GOOGLE_CLIENT_ID").filter(|id| !id.is_empty())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(extends = Object)]
    type TokenClientConfig;
    #[wasm_bindgen(method, setter, js_name = client_id)]
    fn set_client_id(this: &TokenClientConfig, value: &str);
    #[wasm_bindgen(method, setter, js_name = scope)]
    fn set_scope(this: &TokenClientConfig, value: &str);
    #[wasm_bindgen(method, setter, js_name = prompt)]
    fn set_prompt(this: &TokenClientConfig, value: &str);
    #[wasm_bindgen(method, setter, js_name = login_hint)]
    fn set_login_hint(this: &TokenClientConfig, value: &str);
    #[wasm_bindgen(method, setter, js_name = callback)]
    fn set_callback(this: &TokenClientConfig, value: &Function);
    #[wasm_bindgen(method, setter, js_name = error_callback)]
    fn set_error_callback(this: &TokenClientConfig, value: &Function);

    type TokenClient;
    #[wasm_bindgen(method, js_name = requestAccessToken)]
    fn request_access_token(this: &TokenClient);

    type TokenResponse;
    #[wasm_bindgen(method, getter)]
    fn access_token(this: &TokenResponse) -> Option<String>;
    #[wasm_bindgen(method, getter)]
    fn expires_in(this: &TokenResponse) -> JsValue;
    #[wasm_bindgen(method, getter)]
    fn scope(this: &TokenResponse) -> Option<String>;

    #[wasm_bindgen(catch, js_namespace = ["google", "accounts", "oauth2"], js_name = initTokenClient)]
    fn init_token_client(config: &TokenClientConfig) -> Result<TokenClient, JsValue>;
    #[wasm_bindgen(catch, js_namespace = ["google", "accounts", "oauth2"], js_name = revoke)]
    fn revoke_token(access_token: &str, done: &Function) -> Result<(), JsValue>;
}

#[derive(Clone, Debug, PartialEq)]
pub enum SignInError {
    NotConfigured,
    ScriptMissing,
    Cancelled,
    CalendarNotGranted,
}

impl SignInError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::NotConfigured => "This build has no Google client ID, so sign-in is off.",
            Self::ScriptMissing => {
                "Google sign-in did not load. Check your connection or content blocker, then reload."
            }
            Self::Cancelled => {
                "Sign-in was closed before it finished. Try again when you are ready."
            }
            Self::CalendarNotGranted => {
                "Waterline needs both calendar permissions to plan your reminders. Sign in again and tick them."
            }
        }
    }
}

/// Opens Google's consent window. Call this from a click, or the browser blocks the window.
pub async fn request_token(login_hint: Option<&str>) -> Result<Token, SignInError> {
    let client_id = client_id().ok_or(SignInError::NotConfigured)?;
    let mut opened = Ok(());
    let promise = Promise::new(&mut |resolve, reject| {
        let config: TokenClientConfig = Object::new().unchecked_into();
        config.set_client_id(client_id);
        config.set_scope(&SCOPES.join(" "));
        config.set_prompt("");
        if let Some(login_hint) = login_hint {
            config.set_login_hint(login_hint);
        }
        config.set_callback(&resolve);
        config.set_error_callback(&reject);
        match init_token_client(&config) {
            Ok(client) => client.request_access_token(),
            Err(_) => opened = Err(SignInError::ScriptMissing),
        }
    });
    opened?;
    let response: TokenResponse = JsFuture::from(promise)
        .await
        .map_err(|_| SignInError::Cancelled)?
        .unchecked_into();
    let access_token = response.access_token().ok_or(SignInError::Cancelled)?;
    let granted = response.scope().unwrap_or_default();
    let granted: Vec<&str> = granted.split_whitespace().collect();
    if !SCOPES[CALENDAR_SCOPES]
        .iter()
        .all(|scope| granted.contains(scope))
    {
        return Err(SignInError::CalendarNotGranted);
    }
    // Accepts a numeric string too, because Google sends one although it documents a number.
    let expires_in = response.expires_in();
    let lifetime_s = expires_in
        .as_f64()
        .or_else(|| expires_in.as_string()?.parse().ok())
        .unwrap_or(0.0);
    Ok(Token {
        access_token,
        expires_at_ms: now_ms() + lifetime_s * 1000.0 - EXPIRY_MARGIN_MS,
    })
}

/// Withdraws the consent itself, not only this browser's copy of the token.
pub fn revoke(token: &Token) {
    let _ = revoke_token(&token.access_token, &Function::new_no_args(""));
}

#[derive(Clone, Debug, PartialEq)]
pub enum ApiError {
    SignInExpired,
    NotFound,
    Status(u16),
    Offline,
    Unreadable,
}

impl ApiError {
    pub fn message(&self) -> String {
        match self {
            Self::SignInExpired => "Your Google sign-in ended. Sign in again to sync.".into(),
            Self::NotFound => "The Waterline calendar is gone. Sync again to create it.".into(),
            Self::Status(status) => format!("Google Calendar answered with error {status}."),
            Self::Offline => "Google Calendar is out of reach. Your changes are safe here.".into(),
            Self::Unreadable => "Google Calendar sent an answer Waterline cannot read.".into(),
        }
    }
}

pub struct Client {
    token: Token,
}

impl Client {
    pub fn new(token: Token) -> Self {
        Self { token }
    }

    fn request(&self, method: Method, url: &str) -> RequestBuilder {
        RequestBuilder::new(url).method(method).header(
            "Authorization",
            &format!("Bearer {}", self.token.access_token),
        )
    }

    async fn send(
        &self,
        build: impl Fn() -> Result<Request, ApiError>,
    ) -> Result<Response, ApiError> {
        let mut attempt = 0;
        loop {
            let response = build()?.send().await.map_err(|_| ApiError::Offline)?;
            match response.status() {
                200..=299 => return Ok(response),
                401 => return Err(ApiError::SignInExpired),
                404 | 410 => return Err(ApiError::NotFound),
                // Retries 403 as well as 429, because Calendar reports its rate limits as either.
                403 | 429 | 500..=599 if attempt < RETRIES_MAX => {
                    let jitter_ms = (js_sys::Math::random() * 1000.0) as u32;
                    TimeoutFuture::new(1000 * 2_u32.pow(attempt) + jitter_ms).await;
                    attempt += 1;
                }
                status => return Err(ApiError::Status(status)),
            }
        }
    }

    async fn get<T: DeserializeOwned>(
        &self,
        url: &str,
        query: &[(&str, &str)],
    ) -> Result<T, ApiError> {
        self.send(|| {
            self.request(Method::GET, url)
                .query(query.iter().copied())
                .build()
                .map_err(|_| ApiError::Offline)
        })
        .await?
        .json()
        .await
        .map_err(|_| ApiError::Unreadable)
    }

    async fn write(
        &self,
        method: Method,
        url: &str,
        body: &impl Serialize,
    ) -> Result<Response, ApiError> {
        self.send(|| {
            self.request(method.clone(), url)
                .json(body)
                .map_err(|_| ApiError::Unreadable)
        })
        .await
    }

    async fn get_all<T: DeserializeOwned>(
        &self,
        url: &str,
        query: &[(&str, &str)],
    ) -> Result<Vec<T>, ApiError> {
        let mut items = Vec::new();
        let mut page_token: Option<String> = None;
        loop {
            let mut query = query.to_vec();
            if let Some(page_token) = &page_token {
                query.push(("pageToken", page_token));
            }
            let page: Page<T> = self.get(url, &query).await?;
            items.extend(page.items);
            page_token = page.next_page_token;
            if page_token.is_none() {
                return Ok(items);
            }
        }
    }

    pub async fn person(&self) -> Result<Person, ApiError> {
        self.get(USER_INFO, &[]).await
    }

    pub async fn find_or_create_calendar(&self, time_zone: &str) -> Result<String, ApiError> {
        let list_url = format!("{CALENDAR_API}/users/me/calendarList");
        let entries: Vec<CalendarEntry> = self
            .get_all(
                &list_url,
                &[("minAccessRole", "owner"), ("showHidden", "true")],
            )
            .await?;
        if let Some(entry) = own_calendar(&entries) {
            return Ok(entry.id.clone());
        }
        #[derive(serde::Deserialize)]
        struct Created {
            id: String,
        }
        let created: Created = self
            .write(
                Method::POST,
                &format!("{CALENDAR_API}/calendars"),
                &NewCalendar::in_time_zone(time_zone),
            )
            .await?
            .json()
            .await
            .map_err(|_| ApiError::Unreadable)?;
        Ok(created.id)
    }

    fn events_url(calendar_id: &str) -> String {
        format!(
            "{CALENDAR_API}/calendars/{}/events",
            String::from(js_sys::encode_uri_component(calendar_id))
        )
    }

    pub async fn visits(&self, calendar_id: &str) -> Result<Vec<StoredEvent>, ApiError> {
        self.get_all(
            &Self::events_url(calendar_id),
            &[
                ("maxResults", "250"),
                (
                    "privateExtendedProperty",
                    &format!("{KIND_KEY}={KIND_VISIT}"),
                ),
                (
                    "fields",
                    "nextPageToken,items(id,summary,extendedProperties)",
                ),
            ],
        )
        .await
    }

    pub async fn insert_event(&self, calendar_id: &str, event: &Event) -> Result<(), ApiError> {
        self.write(Method::POST, &Self::events_url(calendar_id), event)
            .await
            .map(drop)
    }

    pub async fn replace_event(
        &self,
        calendar_id: &str,
        id: &str,
        event: &Event,
    ) -> Result<(), ApiError> {
        let url = format!("{}/{id}", Self::events_url(calendar_id));
        self.write(Method::PUT, &url, event).await.map(drop)
    }

    /// An event that is already gone counts as deleted.
    pub async fn delete_event(&self, calendar_id: &str, id: &str) -> Result<(), ApiError> {
        let url = format!("{}/{id}", Self::events_url(calendar_id));
        let sent = self
            .send(|| {
                self.request(Method::DELETE, &url)
                    .build()
                    .map_err(|_| ApiError::Offline)
            })
            .await;
        match sent {
            Ok(_) | Err(ApiError::NotFound) => Ok(()),
            Err(error) => Err(error),
        }
    }
}
