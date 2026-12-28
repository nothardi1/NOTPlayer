//! Accounts that the project's owner hands out. They keep someone's lists on
//! the project's server (`docs/admin/translate.php`), for all their devices.

use crate::{http, library::Wire, Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// More than this at once goes in several steps.
pub const PORTION: usize = 300;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub name: String,
    /// Proves the sign-in. The password itself is not kept.
    pub token: String,
    /// How far this device has read the server's changes.
    pub since: u64,
    /// Which kinds of records this device understood when it read them.
    pub knows: u32,
}

/// 1: pictures and days. Older versions of the app passed over those.
const KNOWS: u32 = 1;

fn ask(server: &str, path: &str, body: &Value) -> Result<Value> {
    http::post_json(&format!("{server}{path}"), &[], body).map_err(|e| match e {
        Error::Status { status: 401, .. } => Error::Account(if path == "/login" { "badLogin" } else { "signedOut" }),
        Error::Status { status: 429, .. } => Error::Account("tooMany"),
        // A server from before there were accounts, or the one for Cloudflare.
        Error::Status { status: 404 | 405 | 501, .. } => Error::Account("noAccounts"),
        e => e,
    })
}

pub fn sign_in(server: &str, name: &str, password: &str) -> Result<Account> {
    let v = ask(server, "/login", &json!({ "name": name, "password": password }))?;
    match (v["name"].as_str(), v["token"].as_str()) {
        (Some(name), Some(token)) => Ok(Account { name: name.into(), token: token.into(), since: 0, knows: KNOWS }),
        _ => Err(Error::Account("noAccounts")),
    }
}

pub fn sign_out(server: &str, account: &Account) -> Result<()> {
    ask(server, "/logout", &json!({ "token": account.token })).map(drop)
}

/// Hands over what changed here and returns what changed elsewhere, with the
/// mark for the next time and whether there is more to fetch.
pub fn exchange(server: &str, account: &Account, records: &[Wire]) -> Result<(Vec<Wire>, u64, bool)> {
    let v = ask(server, "/sync", &json!({ "token": account.token, "since": account.since, "records": records }))?;
    let news = serde_json::from_value(v["records"].clone()).map_err(|e| Error::Network(e.to_string()))?;
    Ok((news, v["rev"].as_u64().unwrap_or(account.since), v["more"].as_bool().unwrap_or(false)))
}

/// Brings the lists here and on the server to the same state. The lists are only
/// held while reading and changing them, so the app can go on using them meanwhile.
pub fn sync(server: &str, account: &mut Account, library: &std::sync::Mutex<crate::library::Library>) -> Result<bool> {
    let mut any = false;
    if account.knows < KNOWS {
        (account.since, account.knows) = (0, KNOWS);
    }
    for _ in 0..60 {
        let going = library.lock().unwrap().outgoing(PORTION);
        let (news, rev, more) = exchange(server, account, &going)?;
        account.since = rev;
        let mut l = library.lock().unwrap();
        l.sent(&going);
        any |= l.incoming(news);
        if !more && going.len() < PORTION {
            break;
        }
    }
    Ok(any)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{library::{Library, List}, titles::Title};
    use std::sync::Mutex;

    /// Run by tests/server.py, which starts the server and makes the account.
    #[test]
    #[ignore]
    fn two_devices_with_one_account() {
        let Ok(server) = std::env::var("NP_SERVER") else { return };
        assert_eq!(sign_in(&server, "Hardi", "wrong one").unwrap_err().code(), "badLogin");
        assert_eq!(sync(&server, &mut Account { token: "x".into(), ..Default::default() }, &Mutex::new(Library::open(std::path::Path::new("/nowhere"), "x"))).unwrap_err().code(), "signedOut");
        let film = |n: usize| Title { key: format!("a.example|film{n}"), name: format!("فیلمی {n}"), url: format!("https://a.example/{n}"), ..Default::default() };
        let names = |l: &Mutex<Library>| l.lock().unwrap().entries().iter().map(|s| (s.key.to_owned(), s.entry.name.clone(), s.entry.later > 0)).collect::<Vec<_>>();
        let device = |name: &str| (sign_in(&server, " hardi ", "secret-1").unwrap(), Mutex::new(Library::open(std::path::Path::new("/nowhere"), name)));
        let ((mut a, first), (mut b, second)) = (device("phone"), device("pc"));
        assert_eq!(a.name, "Hardi");
        // More than fits into one step, in both directions.
        (0..820).for_each(|n| first.lock().unwrap().mark(&film(n), List::Watched, true));
        first.lock().unwrap().play(None, 0, 0, 5_000, "2026-12-28");
        second.lock().unwrap().mark(&film(900), List::Later, true);
        second.lock().unwrap().play(None, 0, 0, 7_000, "2026-12-28");
        assert!(!sync(&server, &mut a, &first).unwrap());
        assert!(sync(&server, &mut b, &second).unwrap());
        assert!(sync(&server, &mut a, &first).unwrap());
        assert_eq!(names(&first).len(), 821);
        assert_eq!(names(&first), names(&second));
        assert_eq!((first.lock().unwrap().milliseconds(), second.lock().unwrap().milliseconds()), (12_000, 12_000));
        let picture = "/9j/".to_owned() + &"Ab1+".repeat(8_000);
        first.lock().unwrap().set_face(Some(&picture)).unwrap();
        sync(&server, &mut a, &first).unwrap();
        assert!(sync(&server, &mut b, &second).unwrap());
        assert_eq!(second.lock().unwrap().face(), Some(picture.as_str()), "the same picture everywhere");
        let (mut c, third) = device("tablet");
        sync(&server, &mut c, &third).unwrap();
        assert_eq!(third.lock().unwrap().face(), Some(picture.as_str()));
        second.lock().unwrap().set_face(None).unwrap();
        sync(&server, &mut b, &second).unwrap();
        sync(&server, &mut a, &first).unwrap();
        assert_eq!(first.lock().unwrap().face(), None);
        assert_eq!(first.lock().unwrap().days()["2026-12-28"][""].ms, 12_000);
        second.lock().unwrap().mark(&film(3), List::Watched, false);
        sync(&server, &mut b, &second).unwrap();
        sync(&server, &mut a, &first).unwrap();
        assert_eq!((names(&first).len(), names(&first)), (820, names(&second)));
        assert!(!sync(&server, &mut a, &first).unwrap(), "nothing new");
        sign_out(&server, &a).unwrap();
        assert_eq!(sync(&server, &mut a, &first).unwrap_err().code(), "signedOut");
        assert!(sync(&server, &mut b, &second).is_ok(), "the other device stays signed in");
    }
}
