//! The notifications of the native window, by the notification center of macOS. What to tell is the choice of the page
//! (`ui/src/notice.rs`); a click comes back as `Heard::Clicked`.

use crate::window::Heard;
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSettings,
    UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use serde_json::Value;
use std::ptr::NonNull;
use tao::event_loop::EventLoopProxy;

/// The name of the notification of a session: a new one of it takes the place of the old one.
fn name(session: u64) -> String {
    format!("tf-{session}")
}

fn session(name: &str) -> Option<u64> {
    name.strip_prefix("tf-")?.parse().ok()
}

define_class!(
    // SAFETY: NSObject has no requirements for a subclass, and `Clicks` has no `Drop`.
    #[unsafe(super(NSObject))]
    #[ivars = EventLoopProxy<Heard>]
    struct Clicks;

    unsafe impl NSObjectProtocol for Clicks {}

    unsafe impl UNUserNotificationCenterDelegate for Clicks {
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn clicked(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let of = response.notification().request().identifier().to_string();
            if let Some(session) = session(&of) {
                let _ = self.ivars().send_event(Heard::Clicked(session));
            }
            done.call(());
        }
    }
);

/// The notification center; without one (the binary runs outside of its app) nothing is told.
pub struct Notes {
    center: Option<(Retained<UNUserNotificationCenter>, Retained<Clicks>)>,
    proxy: EventLoopProxy<Heard>,
}

impl Notes {
    pub fn new(proxy: EventLoopProxy<Heard>) -> Notes {
        // macOS ends a process with no bundle that asks for the center
        let bundled = NSBundle::mainBundle().bundleIdentifier().is_some();
        let center = bundled.then(|| {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            let clicks = Clicks::alloc().set_ivars(proxy.clone());
            // SAFETY: `init` of NSObject.
            let clicks: Retained<Clicks> = unsafe { msg_send![super(clicks), init] };
            // the center does not keep its delegate: `Notes` does
            center.setDelegate(Some(ProtocolObject::from_ref(&*clicks)));
            (center, clicks)
        });
        Notes { center, proxy }
    }

    /// Says to the page what macOS allows.
    pub fn state(&self) {
        let Some((center, _)) = &self.center else {
            return;
        };
        let proxy = self.proxy.clone();
        let says = RcBlock::new(move |s: NonNull<UNNotificationSettings>| {
            // SAFETY: macOS gives a valid object for the time of the call.
            let state = match unsafe { s.as_ref() }.authorizationStatus() {
                UNAuthorizationStatus::NotDetermined => "default",
                UNAuthorizationStatus::Denied => "denied",
                _ => "granted",
            };
            let _ = proxy.send_event(Heard::Permission(state));
        });
        center.getNotificationSettingsWithCompletionHandler(&says);
    }

    /// macOS asks the owner, once.
    pub fn ask(&self) {
        let Some((center, _)) = &self.center else {
            return;
        };
        let proxy = self.proxy.clone();
        let said = RcBlock::new(move |yes: Bool, _: *mut NSError| {
            let state = if yes.as_bool() { "granted" } else { "denied" };
            let _ = proxy.send_event(Heard::Permission(state));
        });
        let options = UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound;
        center.requestAuthorizationWithOptions_completionHandler(options, &said);
    }

    /// Shows the notifications of `show` (`session`, `title`, `body`) and takes back the ones of the sessions in
    /// `over`.
    pub fn tell(&self, said: &Value) {
        let Some((center, _)) = &self.center else {
            return;
        };
        let list = |key: &str| said[key].as_array().cloned().unwrap_or_default();
        let over: Vec<Retained<NSString>> = list("over")
            .iter()
            .filter_map(|id| Some(NSString::from_str(&name(id.as_u64()?))))
            .collect();
        if !over.is_empty() {
            let over = NSArray::from_retained_slice(&over);
            center.removeDeliveredNotificationsWithIdentifiers(&over);
        }
        for note in list("show") {
            let Some(id) = note["session"].as_u64() else {
                continue;
            };
            let text = |key: &str| NSString::from_str(note[key].as_str().unwrap_or_default());
            let content = UNMutableNotificationContent::new();
            content.setTitle(&text("title"));
            content.setBody(&text("body"));
            let id = NSString::from_str(&name(id));
            let request =
                UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
            center.addNotificationRequest_withCompletionHandler(&request, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notification_names_its_session() {
        assert_eq!(session(&name(64)), Some(64));
        assert_eq!(session("other"), None);
    }
}
