//! The picture of the task graph of `tf.md`: an egui app for the browser.
//!
//! The page calls `start(canvas_id)` once, `set_layout(text)` with the stored layout, then
//! `set_graph(json)` with the graph (`model::Input`) and `set_highlight(json)` with an array of
//! ids as often as the file or the cone changes; it sends what `take_layout` hands out.

pub mod app;
pub mod areas;
pub mod card;
pub mod focus;
pub mod layout;
pub mod levels;
pub mod lift;
pub mod memory;
pub mod model;
pub mod new_task;
pub mod notice;
pub mod progress;
pub mod refs;
pub mod route;
pub mod seed;
pub mod seen;
pub mod settings;
pub mod tags;
pub mod theme;
pub mod tree;
pub mod wire;

#[cfg(target_arch = "wasm32")]
mod web {
    use crate::app::{send, App, Msg};
    use crate::model::Input;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;

    #[wasm_bindgen]
    pub async fn start(canvas_id: &str) -> Result<(), JsValue> {
        console_error_panic_hook::set_once();
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(canvas_id))
            .ok_or_else(|| JsValue::from_str("no canvas with that id"))?
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .map_err(|_| JsValue::from_str("the element is not a canvas"))?;
        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(App::new(cc)))),
            )
            .await
    }

    #[wasm_bindgen]
    pub fn set_graph(json: &str) -> Result<(), JsValue> {
        let input: Input =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        // a hidden tab draws nothing, so `App` gets it later
        crate::notice::set(&input);
        send(Msg::Graph(input));
        Ok(())
    }

    /// What waits for the owner since the last graph, as JSON `{"show":[{session,title,body}],"over":[session]}`:
    /// the notifications to show, and the sessions whose notification is over. `focused`: the owner looks at the page.
    #[wasm_bindgen]
    pub fn take_notices(focused: bool) -> String {
        serde_json::to_string(&crate::notice::take(focused)).unwrap_or_else(|_| "null".into())
    }

    /// A click on the notification of the session `id`: the page focuses it.
    #[wasm_bindgen]
    pub fn open_session(id: f64) {
        send(Msg::Open(id as u64));
    }

    /// What the browser says of notifications: `default`, `granted` or `denied`, or an empty string when it has none.
    #[wasm_bindgen]
    pub fn set_notify(state: &str) {
        crate::app::set_notify(state);
    }

    /// Whether the owner clicked to turn the notifications on.
    #[wasm_bindgen]
    pub fn take_notify() -> bool {
        crate::app::take_notify()
    }

    /// The picked tasks as a JSON array when they changed since the last call, else `null`.
    #[wasm_bindgen]
    pub fn take_pick() -> String {
        serde_json::to_string(&crate::app::take_pick()).unwrap_or_else(|_| "null".into())
    }

    /// The answer of the server to a play: the page focuses the session it made.
    #[wasm_bindgen]
    pub fn played(answer: &str) {
        send(Msg::Played(answer.to_string()));
    }

    /// Why the server did not start the saved plan of the session `session`.
    #[wasm_bindgen]
    pub fn refused(session: f64, why: &str) {
        send(Msg::Refused(session as u64, why.to_string()));
    }

    /// The tasks of a list of `plan` that was opened, as JSON, else `null`: the server lets a small model
    /// look at them.
    #[wasm_bindgen]
    pub fn take_groom() -> String {
        serde_json::to_string(&crate::app::take_groom()).unwrap_or_else(|_| "null".into())
    }

    /// What the owner did to the groomings since the last call, as a JSON array of `[path, body]`, in order:
    /// each is a `POST`, and the ones after a refused one of the same task are not sent.
    #[wasm_bindgen]
    pub fn take_grooming() -> String {
        serde_json::to_string(&crate::app::take_grooming()).unwrap_or_else(|_| "[]".into())
    }

    /// Why the server did not do what the owner wanted of the grooming of the task `id`.
    #[wasm_bindgen]
    pub fn groom_refused(id: f64, why: &str) {
        send(Msg::GroomRefused(id as u64, why.to_string()));
    }

    /// A click on the play button as JSON `[tasks, model, on]`, else `null`; `on`: in the conversation of their session.
    #[wasm_bindgen]
    pub fn take_play() -> String {
        serde_json::to_string(&crate::app::take_play()).unwrap_or_else(|_| "null".into())
    }

    /// The task the owner created in the window, the body of `POST /new`, or nothing.
    #[wasm_bindgen]
    pub fn take_new() -> Vec<u8> {
        crate::app::take_new().unwrap_or_default()
    }

    /// The next request about the unfinished tasks: `list`, `images <key>`, `keep` with the body in `draft_body`, or
    /// an empty string.
    #[wasm_bindgen]
    pub fn take_draft() -> String {
        use crate::new_task::Ask;
        match crate::app::take_draft() {
            None => String::new(),
            Some(Ask::List) => "list".into(),
            Some(Ask::Images(key)) => format!("images {key}"),
            Some(Ask::Keep(body)) => {
                BODY.with(|b| *b.borrow_mut() = body);
                "keep".into()
            }
        }
    }

    thread_local! {
        static BODY: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// The body of the `keep` that `take_draft` said last.
    #[wasm_bindgen]
    pub fn draft_body() -> Vec<u8> {
        BODY.with(|b| b.take())
    }

    /// The unfinished tasks the server keeps, as JSON, or with `ok` false why there are none.
    #[wasm_bindgen]
    pub fn set_drafts(ok: bool, said: &str) {
        let said = said.to_string();
        send(Msg::Drafts(if ok { Ok(said) } else { Err(said) }));
    }

    /// The images of the unfinished task `key`, or with `why` that they do not come.
    #[wasm_bindgen]
    pub fn set_draft_images(key: f64, bytes: Vec<u8>, why: &str) {
        let bytes = match why {
            "" => Ok(bytes),
            why => Err(why.to_string()),
        };
        send(Msg::DraftImages(key as u64, bytes));
    }

    /// What a model is to be asked about the task that is typed, as JSON `[number, body]`, else `null`.
    #[wasm_bindgen]
    pub fn take_propose() -> String {
        serde_json::to_string(&crate::app::take_propose()).unwrap_or_else(|_| "null".into())
    }

    /// What the server said to it: the proposals, or with `ok` false why there are none.
    #[wasm_bindgen]
    pub fn proposed(number: f64, ok: bool, said: &str) {
        let said = said.to_string();
        send(Msg::Proposed(
            number as u64,
            if ok { Ok(said) } else { Err(said) },
        ));
    }

    /// What the server is to be asked about the settings of a project, as JSON `[number, project, body]`, else
    /// `null`: an empty body reads them.
    #[wasm_bindgen]
    pub fn take_config() -> String {
        serde_json::to_string(&crate::app::take_config()).unwrap_or_else(|_| "null".into())
    }

    /// What the server said to it: the settings, or with `ok` false why not.
    #[wasm_bindgen]
    pub fn configured(number: f64, ok: bool, said: &str) {
        let said = said.to_string();
        send(Msg::Configured(
            number as u64,
            if ok { Ok(said) } else { Err(said) },
        ));
    }

    /// The next request of the window that seeds a project, as JSON `[number, url, body]`, else `null`: with an
    /// empty body it is a `GET`.
    #[wasm_bindgen]
    pub fn take_seed() -> String {
        serde_json::to_string(&crate::app::take_seed()).unwrap_or_else(|_| "null".into())
    }

    /// What the server said to it, or with `ok` false why not.
    #[wasm_bindgen]
    pub fn seeded(number: f64, ok: bool, said: &str) {
        let said = said.to_string();
        send(Msg::Seeded(
            number as u64,
            if ok { Ok(said) } else { Err(said) },
        ));
    }

    /// The image to show beside the pointer as JSON `[url, x, y]`, else `null`.
    #[wasm_bindgen]
    pub fn wants_preview() -> String {
        serde_json::to_string(&crate::app::wants_preview()).unwrap_or_else(|_| "null".into())
    }

    /// What the server said to a new task: its id, or with `ok` false why there is none.
    #[wasm_bindgen]
    pub fn created(ok: bool, said: &str) {
        let said = said.to_string();
        send(Msg::Created(if ok { Ok(said) } else { Err(said) }));
    }

    /// The id of the session of a click on its `end` button as JSON, else `null`.
    #[wasm_bindgen]
    pub fn take_end() -> String {
        serde_json::to_string(&crate::app::take_end()).unwrap_or_else(|_| "null".into())
    }

    /// What the owner clicked beside the version (`check`, `update`, `restart`), or an empty string.
    #[wasm_bindgen]
    pub fn take_update() -> String {
        crate::app::take_update().unwrap_or_default().into()
    }

    /// The click on `stop the server` (`stop`, or `stop yes` after the question), or an empty string.
    #[wasm_bindgen]
    pub fn take_stop() -> String {
        crate::app::take_stop().unwrap_or_default().into()
    }

    /// What still works, as the server said when it was asked to stop.
    #[wasm_bindgen]
    pub fn set_work(work: &str) {
        crate::app::set_work(work);
    }

    /// What the owner clicked in the row of the account (`login`, `cancel`, `logout`), or an empty string.
    #[wasm_bindgen]
    pub fn take_account() -> String {
        crate::app::take_account().unwrap_or_default().into()
    }

    /// Whether the owner types: a page that loads itself again would lose the text.
    #[wasm_bindgen]
    pub fn typing() -> bool {
        crate::app::typing()
    }

    /// What the owner did to the plans of the sessions since the last call, as a JSON array of
    /// `[session, action, body]`, in order; `[]` when nothing.
    #[wasm_bindgen]
    pub fn take_plan() -> String {
        serde_json::to_string(&crate::app::take_plan()).unwrap_or_else(|_| "[]".into())
    }

    /// The session whose log the page shows, as JSON `[session, entries]`, else `null`: the page fetches
    /// `session/<session>/log` when it changes.
    #[wasm_bindgen]
    pub fn wants_log() -> String {
        serde_json::to_string(&crate::app::wants_log()).unwrap_or_else(|_| "null".into())
    }

    /// The log of the session `session`.
    #[wasm_bindgen]
    pub fn set_log(session: f64, json: &str) -> Result<(), JsValue> {
        let log = serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        send(Msg::Log(session as u64, log));
        Ok(())
    }

    /// The stored layout, as the lines `GET /layout` gives: the page sets it before the first graph.
    #[wasm_bindgen]
    pub fn set_layout(text: &str) {
        send(Msg::Layout(text.to_string()));
    }

    /// The changes of the layout as lines for `POST /layout`, or an empty string when there is
    /// nothing to send yet: they are held back while the layout changes. `force` gives them at
    /// once, for a page that closes.
    #[wasm_bindgen]
    pub fn take_layout(force: bool) -> String {
        crate::app::take_layout(force).unwrap_or_default()
    }

    /// What the owner sees, as JSON (`seen::Seen`): the native window gives it to the server when it changed.
    #[wasm_bindgen]
    pub fn seen() -> String {
        crate::app::seen()
    }

    /// Shows with the first graph what another page showed, the JSON of its `seen`.
    #[wasm_bindgen]
    pub fn set_seen(json: &str) -> Result<(), JsValue> {
        let seen = serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        send(Msg::Seen(seen));
        Ok(())
    }

    #[wasm_bindgen]
    pub fn set_highlight(json: &str) -> Result<(), JsValue> {
        let ids: Vec<u64> =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        send(Msg::Highlight(ids.into_iter().collect()));
        Ok(())
    }
}
