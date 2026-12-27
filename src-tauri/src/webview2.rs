//! Windows only: hooks into the WebView2 control for the things Tauri has no
//! setting for. These are blocking single requests, adding per-site fixes
//! before a page starts, and following a page into full screen.

use crate::{browser, App};
use notplayer_core::shield::{data_parts, host_of, Shield, Verdict};
use std::{cell::RefCell, collections::HashSet, rc::Rc, sync::Arc};
use tauri::{AppHandle, Manager};
use webview2_com::{
    take_pwstr, AddScriptToExecuteOnDocumentCreatedCompletedHandler, ContainsFullScreenElementChangedEventHandler,
    Microsoft::Web::WebView2::Win32::*,
    NavigationStartingEventHandler, WebResourceRequestedEventHandler,
};
use windows::{
    core::{w, Interface, BOOL, HSTRING, PWSTR},
    Win32::UI::Shell::SHCreateMemStream,
};

/// The address of the page a web view shows.
pub type Where = Arc<dyn Fn() -> String + Send + Sync>;

/// A picture of a single clear dot.
const DOT: &[u8] = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\0\0\0!\xf9\x04\x01\0\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;";

/// `hidden` is for pages nobody looks at: they load no pictures, films or fonts.
///
/// # Safety
/// Must run on the thread that owns the web view.
pub unsafe fn install(
    app: &AppHandle,
    at: Where,
    hidden: bool,
    controller: ICoreWebView2Controller,
    env: ICoreWebView2Environment,
) -> windows::core::Result<()> {
    let core = controller.CoreWebView2()?;
    let shield = app.state::<App>().shield.clone();
    let mut token = 0;

    // The newer call also covers players inside frames from other sites, which
    // is where most film pages keep them.
    match core.cast::<ICoreWebView2_22>() {
        Ok(new) => new.AddWebResourceRequestedFilterWithRequestSourceKinds(
            w!("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
        )?,
        Err(_) => core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?,
    }

    let (place, filter) = (at.clone(), shield.clone());
    core.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let request = args.Request()?;
            let url = read(|p| request.Uri(p))?;
            let page = place();
            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut context)?;
            let kind = kind(context, &url, &page);
            let answer = match filter.check(&url, &page, kind) {
                // Not simply refused, because pages then put another picture in its place.
                Verdict::Allow if hidden && kind == "image" => {
                    SHCreateMemStream(Some(DOT)).and_then(|b| env.CreateWebResourceResponse(&b, 200, w!("OK"), w!("Content-Type: image/gif")).ok())
                }
                Verdict::Allow if hidden && matches!(kind, "media" | "font") => None,
                Verdict::Allow => return Ok(()),
                Verdict::Replace(data) => data_parts(&data).and_then(|(mime, body)| {
                    let headers = format!("Content-Type: {mime}\nAccess-Control-Allow-Origin: *");
                    let body = SHCreateMemStream(Some(&body))?;
                    env.CreateWebResourceResponse(&body, 200, w!("OK"), &HSTRING::from(headers)).ok()
                }),
                Verdict::Block => None,
            };
            let answer = match answer {
                Some(a) => a,
                None => env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?,
            };
            args.SetResponse(&answer)
        })),
        &mut token,
    )?;

    // Site fixes stay registered, so each site is added once per run.
    let seen: Rc<RefCell<HashSet<String>>> = Rc::default();
    let (place, filter, known) = (at.clone(), shield.clone(), seen.clone());
    core.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |core, args| {
            if let (Some(core), Some(args)) = (core, args) {
                add_fixes(&place(), &filter, &known, &core, &read(|p| args.Uri(p))?);
            }
            Ok(())
        })),
        &mut token,
    )?;
    let (place, filter, known) = (at, shield, seen);
    core.add_FrameNavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |core, args| {
            if let (Some(core), Some(args)) = (core, args) {
                add_fixes(&place(), &filter, &known, &core, &read(|p| args.Uri(p))?);
            }
            Ok(())
        })),
        &mut token,
    )?;

    if hidden {
        return Ok(());
    }
    let handle = app.clone();
    core.add_ContainsFullScreenElementChanged(
        &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |core, _| {
            if let Some(core) = core {
                let mut full = BOOL::default();
                core.ContainsFullScreenElement(&mut full)?;
                // Resizing from inside the event would wait on this very thread.
                let handle = handle.clone();
                std::thread::spawn(move || browser::on_fullscreen(&handle, full.as_bool()));
            }
            Ok(())
        })),
        &mut token,
    )?;
    Ok(())
}

unsafe fn add_fixes(
    page: &str,
    shield: &Arc<Shield>,
    known: &Rc<RefCell<HashSet<String>>>,
    core: &ICoreWebView2,
    url: &str,
) {
    // Before the full lists are ready there is nothing worth remembering yet.
    if !shield.status().rules_ready {
        return;
    }
    let Some(host) = host_of(url) else { return };
    let script = shield.page_script(url, if page.is_empty() { url } else { page });
    if script.is_empty() || !known.borrow_mut().insert(host) {
        return;
    }
    let _ = core.AddScriptToExecuteOnDocumentCreated(
        &HSTRING::from(script),
        &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
    );
}

unsafe fn read(get: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> windows::core::Result<String> {
    let mut p = PWSTR::null();
    get(&mut p)?;
    Ok(take_pwstr(p))
}

fn kind(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT, url: &str, page: &str) -> &'static str {
    match context {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT if url == page => "document",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "fetch",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        _ => "other",
    }
}
