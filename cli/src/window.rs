//! The native window of `tf ui`: the page of the server in the web view of macOS, a process of its own. Closing it
//! ends this process only, never the server.
//!
//! The page and the window talk in two ways. The page posts JSON to `window.ipc`: `{"do":"notify","show":[..],
//! "over":[..]}`, `{"do":"state"}` and `{"do":"ask"}` (for the permission to notify) and `{"do":"flushed"}`. The window calls
//! `tf_native`, which the page has: `permission(state)`, `open(session)` and `flush()`.

use crate::{index, notify, ui};
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem as Item, Submenu};
use serde_json::Value;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{BackgroundThrottlingPolicy, NewWindowResponse, WebViewBuilder};

/// How long a window that closes waits for the page to send what it did not send yet.
const FLUSH: Duration = Duration::from_millis(500);

/// What reaches the loop of the window from outside.
#[derive(Debug)]
pub enum Heard {
    /// The page said something (`window.ipc`).
    Page(String),
    /// What macOS says of the notifications: `default`, `granted` or `denied`.
    Permission(&'static str),
    /// A click on the notification of that session.
    Clicked(u64),
    /// The item `Quit` of the menu.
    Quit,
}

/// The port of the server, which is started when none runs.
fn server(home: &Path) -> Option<u16> {
    if let Some(port) = ui::running_port(home) {
        return Some(port);
    }
    // the installed `tf`, not the copy in the app: it is the one that `tf update` keeps new
    let installed = home.join(".tf/bin/tf");
    let tf = match installed.is_file() {
        true => installed,
        false => std::env::current_exe().ok()?,
    };
    let mut start = Command::new(tf);
    start.args(["ui", "--no-open"]).stdin(Stdio::null());
    start.output().ok()?;
    ui::running_port(home)
}

fn address(port: u16) -> String {
    format!("http://127.0.0.1:{port}/?native=1")
}

/// Whether the url is a page of the server, which the window shows itself.
fn own(url: &str) -> bool {
    url.starts_with("http://127.0.0.1:") || url.starts_with("about:")
}

/// A link to somewhere else opens in the browser.
fn browse(url: &str) {
    if url.starts_with("https://") || url.starts_with("http://") {
        let _ = Command::new("open").arg(url).status();
    }
}

/// The menu. macOS has the shortcuts of a text field (copy, paste) from its items only.
fn menu() -> muda::Result<(Menu, MenuItem)> {
    let quit = Accelerator::new(Modifiers::META, Code::KeyQ);
    let quit = MenuItem::new("Quit tf", true, Some(quit));
    let line = Item::separator;
    let app = Submenu::with_items(
        "tf",
        true,
        &[
            &Item::hide(None),
            &Item::hide_others(None),
            &Item::show_all(None),
            &line(),
            &quit,
        ],
    )?;
    let edit = Submenu::with_items(
        "Edit",
        true,
        &[
            &Item::undo(None),
            &Item::redo(None),
            &line(),
            &Item::cut(None),
            &Item::copy(None),
            &Item::paste(None),
            &Item::select_all(None),
        ],
    )?;
    let window = Submenu::with_items(
        "Window",
        true,
        &[
            &Item::minimize(None),
            &Item::fullscreen(None),
            &line(),
            &Item::close_window(None),
        ],
    )?;
    Ok((Menu::with_items(&[&app, &edit, &window])?, quit))
}

pub fn run() -> ExitCode {
    match show() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tf ui: {e}");
            ExitCode::FAILURE
        }
    }
}

fn show() -> Result<(), String> {
    let home = index::home().ok_or("$HOME is not set")?;
    let mut port = server(&home);
    let events = EventLoopBuilder::<Heard>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("tf")
        .with_inner_size(LogicalSize::new(1440.0, 900.0))
        .with_min_inner_size(LogicalSize::new(640.0, 400.0))
        .build(&events)
        .map_err(|e| e.to_string())?;
    let (menu, quit) = menu().map_err(|e| e.to_string())?;
    menu.init_for_nsapp();
    let (proxy, quit) = (
        std::sync::Mutex::new(events.create_proxy()),
        quit.id().clone(),
    );
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        if *e.id() == quit {
            let _ = proxy.lock().unwrap().send_event(Heard::Quit);
        }
    })));

    let proxy = events.create_proxy();
    let page = WebViewBuilder::new()
        // a session begins to wait while the window is hidden: the page has to run then
        .with_background_throttling(BackgroundThrottlingPolicy::Disabled)
        .with_accept_first_mouse(true)
        .with_ipc_handler(move |said| {
            if own(&said.uri().to_string()) {
                let _ = proxy.send_event(Heard::Page(said.into_body()));
            }
        })
        .with_navigation_handler(|url| {
            let own = own(&url);
            if !own {
                browse(&url);
            }
            own
        })
        .with_new_window_req_handler(|url, _| {
            browse(&url);
            NewWindowResponse::Deny
        });
    let page = match port {
        Some(port) => page.with_url(address(port)),
        None => page.with_html(
            "<body style='font:14px sans-serif;background:#1b1b1b;color:#ddd;padding:2em'>\
             the server of tf does not start: run <code>tf ui</code> in a terminal, it says why",
        ),
    };
    let page = page.build(&window).map_err(|e| e.to_string())?;
    let notes = notify::Notes::new(events.create_proxy());

    let mut closes: Option<Instant> = None;
    events.run(move |event, _, flow| {
        let call = |js: &str| {
            let _ = page.evaluate_script(&format!("window.tf_native?.{js}"));
        };
        let front = || {
            window.set_minimized(false);
            window.set_visible(true);
            window.set_focus();
        };
        let mut close = || {
            if closes.is_none() {
                closes = Some(Instant::now() + FLUSH);
                call("flush()");
            }
        };
        let mut over = false;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => close(),
            // the owner comes back: the server may be a new one, on another port
            Event::Reopen { .. }
            | Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            } => {
                if matches!(event, Event::Reopen { .. }) {
                    front();
                }
                let now = ui::running_port(&home);
                if now.is_some() && now != port {
                    port = now;
                    let _ = page.load_url(&address(port.unwrap_or_default()));
                }
            }
            Event::UserEvent(Heard::Quit) => close(),
            Event::UserEvent(Heard::Permission(state)) => call(&format!("permission('{state}')")),
            Event::UserEvent(Heard::Clicked(session)) => {
                front();
                call(&format!("open({session})"));
            }
            Event::UserEvent(Heard::Page(said)) => {
                let said: Value = serde_json::from_str(&said).unwrap_or_default();
                match said["do"].as_str() {
                    Some("notify") => notes.tell(&said),
                    Some("ask") => notes.ask(),
                    Some("state") => notes.state(),
                    Some("flushed") => over = closes.is_some(),
                    _ => {}
                }
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => over = closes.is_some(),
            _ => {}
        }
        *flow = match closes {
            _ if over => ControlFlow::Exit,
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        };
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_page_of_the_server_stays_in_the_window() {
        assert!(own(&address(7878)) && own("about:blank"));
        assert!(!own("https://github.com/blitzarx1/tf") && !own("http://example.com/127.0.0.1:"));
        assert!(!own("http://127.0.0.1.example.com/"));
    }
}
