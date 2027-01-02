//! What is laid in a storage or taken from it: a weapon with its rounds, or a number of an item.
//! The page of the homes asks, or the phone's for the group's chest; the server does the exchange,
//! and only then does the body follow: a cut in between neither loses nor doubles anything. From
//! the asking to the answer nothing the character owns is told to the server, or a list from
//! before would undo what it did.
//!
//! The phone's side runs on its own thread ([`ask`], [`hear`]), the body's in the game's frame
//! ([`next`], [`send`]).

use std::sync::{Mutex, MutexGuard};

use serde_json::Value;
use seventh_house::food;
use seventh_house::talk::{GotWeapon, HasNow, STASH_PUT, STASH_TAKE};
use seventh_proto::phone::{Call, Says};

/// A frame that never comes (a pause, a black screen): the page is told no by itself. Longer than
/// what was taken last may be on its way to the body.
const WAITS_MS: u64 = 8_000;

/// Who asks: each has its own numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    Phone,
    Home,
}

/// The connection, and the character: with another of either, only the server's list is true.
pub type During = (u32, i64);

#[derive(Debug, Default)]
enum Step {
    #[default]
    Idle,
    /// The page asked; what the server knows of the character has to be true first.
    Asked { lane: Lane, number: u32, route: String, data: Value, until: u64 },
    Sent { lane: Lane, number: u32, during: During },
    Done { during: During, change: Change },
}

/// What the server did, for the body to follow.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Change {
    pub gone: Option<u32>,
    pub got: Option<GotWeapon>,
    pub stack: Option<HasNow>,
}

/// What is asked, as far as the body has a say in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wants {
    /// To lay this weapon in.
    Lay(u32),
    /// To take so many of an item.
    Take(u32, u32),
    Other,
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Nothing,
    /// To be sent once everything the character owns is known there.
    Wants(Wants),
    Waiting,
    Done(Change),
    /// The connection went before the answer came: the server alone knows.
    Lost,
}

static CHEST: Mutex<Step> = Mutex::new(Step::Idle);

fn chest() -> MutexGuard<'static, Step> {
    CHEST.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn is_exchange(route: &str) -> bool {
    matches!(route, "crew.chest.put" | "crew.chest.take" | STASH_PUT | STASH_TAKE | food::PUT | food::TAKE)
}

fn small(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|w| u32::try_from(w).ok())
}

impl Step {
    fn ask(&mut self, lane: Lane, number: u32, route: &str, data: &Value, now: u64) -> bool {
        let free = match self {
            Step::Idle => true,
            Step::Asked { until, .. } => now >= *until,
            _ => false,
        };
        if free {
            *self = Step::Asked { lane, number, route: route.into(), data: data.clone(), until: now + WAITS_MS };
        }
        free
    }

    fn hear(&mut self, from: Lane, says: &Says) {
        let Step::Sent { lane, number, during } = *self else { return };
        if says.number != number || from != lane {
            return;
        }
        let said: Value = if says.ok { serde_json::from_str(&says.body).unwrap_or_default() } else { Value::Null };
        let change = Change {
            gone: small(&said["gone"]),
            got: serde_json::from_value(said["got"].clone()).ok(),
            stack: serde_json::from_value(said["stack"].clone()).ok(),
        };
        *self = if change == Change::default() { Step::Idle } else { Step::Done { during, change } };
    }

    fn next(&mut self, now: u64, now_in: During) -> Next {
        match self {
            Step::Idle => return Next::Nothing,
            Step::Asked { route, data, until, .. } if now < *until => {
                let lays = route.ends_with(".put");
                return Next::Wants(match (small(&data["weapon"]), small(&data["item"]), small(&data["n"])) {
                    (Some(w), ..) if lays => Wants::Lay(w),
                    (_, Some(item), Some(n)) if !lays => Wants::Take(item, n),
                    _ => Wants::Other,
                });
            }
            Step::Asked { .. } => {}
            // The list that came with a new connection has it already.
            Step::Sent { during, .. } | Step::Done { during, .. } if *during != now_in => {
                *self = Step::Idle;
                return Next::Lost;
            }
            Step::Sent { .. } => return Next::Waiting,
            Step::Done { .. } => {}
        }
        match std::mem::take(self) {
            Step::Done { change, .. } => Next::Done(change),
            _ => Next::Nothing,
        }
    }

    fn send(&mut self, during: During, bare: bool, most: Option<u32>) -> Option<(Lane, Call)> {
        let Step::Asked { lane, number, route, mut data, .. } = std::mem::take(self) else { return None };
        if bare {
            data["bare"] = true.into();
        }
        if let Some(most) = most {
            data["n"] = most.into();
        }
        *self = Step::Sent { lane, number, during };
        Some((lane, Call { number, route, body: data.to_string() }))
    }
}

/// False: one is under way already.
pub fn ask(lane: Lane, number: u32, route: &str, data: &Value, now: u64) -> bool {
    chest().ask(lane, number, route, data, now)
}

/// Every answer the server gives, whether the page is there to read it or not.
pub fn hear(lane: Lane, says: &Says) {
    chest().hear(lane, says);
}

pub fn next(now: u64, during: During) -> Next {
    chest().next(now, during)
}

/// `bare`: its rounds stay with another weapon that takes the same. `most`: no more than so many.
pub fn send(during: During, bare: bool, most: Option<u32>) -> Option<(Lane, Call)> {
    chest().send(during, bare, most)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const IN: During = (1, 4);

    fn says(number: u32, body: Value) -> Says {
        Says { number, ok: true, body: body.to_string() }
    }

    #[test]
    fn the_body_follows_the_server_and_only_once() {
        let mut c = Step::default();
        assert!(c.ask(Lane::Phone, 7, "crew.chest.put", &json!({ "weapon": 5 }), 0));
        assert!(!c.ask(Lane::Home, 8, STASH_PUT, &json!({ "weapon": 6 }), 10), "one at a time");
        assert_eq!(c.next(10, IN), Next::Wants(Wants::Lay(5)));
        let (lane, call) = c.send(IN, true, None).unwrap();
        assert_eq!((lane, call.number, serde_json::from_str::<Value>(&call.body).unwrap()), (Lane::Phone, 7, json!({ "weapon": 5, "bare": true })));
        c.hear(Lane::Phone, &says(6, json!({ "gone": 9 })));
        c.hear(Lane::Home, &says(7, json!({ "gone": 9 })));
        assert_eq!(c.next(20, IN), Next::Waiting, "another's answer");
        c.hear(Lane::Phone, &says(7, json!({ "gone": 5 })));
        assert_eq!(c.next(30, IN), Next::Done(Change { gone: Some(5), ..Change::default() }));
        assert_eq!(c.next(40, IN), Next::Nothing);
        assert!(c.ask(Lane::Phone, 9, "crew.chest.take", &json!({ "id": 1 }), 50));
        assert_eq!(c.next(50, IN), Next::Wants(Wants::Other));
        c.send(IN, false, None);
        c.hear(Lane::Phone, &says(9, json!({ "got": { "weapon": 5, "rounds": null } })));
        assert_eq!(c.next(60, IN), Next::Done(Change { got: Some(GotWeapon { weapon: 5, rounds: None }), ..Change::default() }));
    }

    #[test]
    fn a_number_of_an_item_goes_through_the_homes_lane() {
        let mut c = Step::default();
        assert!(c.ask(Lane::Home, 7, STASH_TAKE, &json!({ "item": 5, "n": 40 }), 0));
        assert_eq!(c.next(10, IN), Next::Wants(Wants::Take(5, 40)));
        let (lane, call) = c.send(IN, false, Some(12)).unwrap();
        assert_eq!((lane, serde_json::from_str::<Value>(&call.body).unwrap()), (Lane::Home, json!({ "item": 5, "n": 12 })));
        let stack = HasNow { item: 5, slot: 9, n: 13 };
        c.hear(Lane::Home, &says(7, json!({ "stack": stack, "now": { "items": [[5, 28]] } })));
        assert_eq!(c.next(30, IN), Next::Done(Change { stack: Some(stack), ..Change::default() }));
        assert!(c.ask(Lane::Home, 8, STASH_PUT, &json!({ "item": 5, "n": 1 }), 50));
        assert_eq!(c.next(50, IN), Next::Wants(Wants::Other));
    }

    #[test]
    fn a_no_changes_nothing_and_a_cut_leaves_it_to_the_server() {
        let mut c = Step::default();
        c.ask(Lane::Phone, 1, "crew.chest.take", &json!({ "id": 1 }), 0);
        c.send(IN, false, None);
        c.hear(Lane::Phone, &Says { number: 1, ok: false, body: "group: taken".into() });
        assert_eq!(c.next(0, IN), Next::Nothing);
        // Another connection, or another character on the same one.
        for (answered, then) in [(false, (2, 4)), (true, (2, 4)), (false, (1, 5)), (true, (1, 5))] {
            c.ask(Lane::Home, 2, STASH_PUT, &json!({ "item": 5, "n": 2 }), 0);
            c.send(IN, false, None);
            if answered {
                c.hear(Lane::Home, &says(2, json!({ "stack": { "item": 5, "slot": 0, "n": 0 } })));
            }
            assert_eq!((c.next(0, then), c.next(0, then)), (Next::Lost, Next::Nothing));
        }
        c.ask(Lane::Phone, 3, "crew.chest.put", &json!({ "weapon": 5 }), 0);
        assert_eq!(c.next(WAITS_MS, IN), Next::Nothing, "never sent: the page was told no");
        assert!(c.send(IN, false, None).is_none());
    }
}
