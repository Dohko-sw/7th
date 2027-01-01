//! The tablet of a group that has a base: a wide page of [`crate::homes`]'s window. It knows
//! nothing by itself: what it asks goes the way the phone's questions go, to the same routes, and
//! the group and its members are those the phone shows. Opened from the menu in the game and from
//! the phone.

use std::sync::atomic::{AtomicBool, Ordering};

use seventh_house::page::{Mode, Push};
use seventh_house::raid::{NO, TABLET};
use seventh_proto::phone::{Call, MOST_CALL};
use seventh_proto::roster::Ask;
use serde_json::Value;

use crate::homes::page::Desk;
use crate::net::{ASK_TABLET, Outgoing, Shared};

/// What it may ask, besides what is the group's own (`group.`).
const ROUTES: [&str; 7] = ["crew", "crew.role", "crew.bank", "crew.photo", "bank.group", "tab.home", "tab.unlock"];
const WAITS_MS: u64 = 15_000;

static OPEN: AtomicBool = AtomicBool::new(false);

/// Shows it, as soon as nothing else is on the screen.
pub(crate) fn open() {
    OPEN.store(true, Ordering::Relaxed);
}

/// The player's group has a base, so they have a tablet.
pub(crate) fn has(net: &Shared) -> bool {
    net.crew.is_some_and(|c| c.base != 0)
}

#[derive(Debug, Default)]
pub struct Tablet {
    /// The last of what the server said that was looked at.
    heard: u64,
    count: u32,
    /// The number asked, the page's own for it, and until when.
    waits: Vec<(u32, u32, u64)>,
    party: Option<Value>,
    out: Vec<Outgoing>,
}

impl Tablet {
    /// A question of the page's.
    pub fn ask(&mut self, n: u32, route: String, data: &Value, now: u64) -> Result<(), String> {
        let count = (self.count + 1) & 0xFFFF;
        let asks = match route.strip_prefix("group.") {
            Some(what) => {
                let ask = crate::phone::group_ask(what, data).ok_or("Ce n'est pas possible.")?;
                Outgoing::Ask { number: ASK_TABLET + count, ask: Ask::Group(ask) }
            }
            None if ROUTES.contains(&route.as_str()) => {
                let body = data.to_string();
                if body.len() > MOST_CALL {
                    return Err("Le texte est trop long.".into());
                }
                Outgoing::Call(Call { number: TABLET + count, route, body })
            }
            None => return Err("Ce n'est pas possible.".into()),
        };
        self.count = count;
        let (Outgoing::Ask { number, .. } | Outgoing::Call(Call { number, .. })) = &asks else { return Ok(()) };
        self.waits.push((*number, n, now + WAITS_MS));
        self.out.push(asks);
        Ok(())
    }

    /// One frame: what was asked goes, what was answered comes.
    pub(crate) fn step(&mut self, now: u64, net: &Shared, d: &mut Desk, out: &mut Vec<Outgoing>) {
        if OPEN.swap(false, Ordering::Relaxed) && d.mode() == Mode::None {
            if d.dead {
                crate::shops::tell_player("La tablette ne peut pas s'ouvrir : sa page manque ou n'a pas démarré.");
            } else if has(net) {
                self.party = None;
                d.show(Mode::Tablet);
            } else {
                crate::shops::tell_player("La tablette vient avec la base du groupe.");
            }
        }
        out.append(&mut self.out);
        let shown = d.mode() == Mode::Tablet;
        let heard = self.heard;
        for (seq, says) in net.tablet.iter().filter(|s| s.0 > heard) {
            self.heard = *seq;
            if says.number == 0 {
                if shown {
                    d.push(&Push::Stirs {});
                }
                continue;
            }
            let Some(i) = self.waits.iter().position(|w| w.0 == says.number) else { continue };
            let (_, n, _) = self.waits.remove(i);
            d.answer(n, if says.ok { Ok(serde_json::from_str(&says.body).unwrap_or(Value::Null)) } else { Err(refusal(&says.body)) });
        }
        self.waits.retain(|w| {
            let waits = now < w.2;
            if !waits {
                d.answer(w.1, Err("Le serveur ne répond pas. Réessaie.".into()));
            }
            waits
        });
        if !shown {
            return;
        }
        if !has(net) {
            // Sold, or one left the group.
            return d.show(Mode::None);
        }
        if let (Some(me), Some(party)) = (&net.playing, &net.party) {
            let party = crate::phone::group_json(me.id, party, net.crew);
            if self.party.as_ref() != Some(&party) {
                d.push(&Push::Party { party: party.clone() });
                self.party = Some(party);
            }
        }
    }

    /// The page starts again: all of it is said once more.
    pub fn say_again(&mut self) {
        self.party = None;
    }
}

/// The server's no, as a sentence.
fn refusal(why: &str) -> String {
    match why {
        "group: full" => crate::hub::FULL.into(),
        "group: not enough money" => "Le compte du groupe n'a pas assez d'argent.".into(),
        "not enough money" => "Tu n'as pas assez d'argent sur ton compte.".into(),
        "group: no base" => "Ton groupe n'a pas de base.".into(),
        "group: account full" => "Ce compte ne peut pas recevoir autant.".into(),
        "amount" => "Entre un montant valable.".into(),
        "too fast" => "Doucement ! Attends quelques secondes.".into(),
        _ => match why.strip_prefix(NO) {
            Some(text) => {
                let mut chars = text.chars();
                chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
            }
            None => crate::hub::refusal(why).into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_phone::Tell;
    use crate::net::ConnState;
    use seventh_house::raid::Crew;
    use seventh_proto::group::{Group, Party};
    use seventh_proto::phone::Says;
    use seventh_proto::roster::GroupAsk;

    fn net(base: i64) -> Shared {
        let mut net = Shared::new("me");
        net.state = ConnState::Welcomed { id: 7 };
        net.playing = Some(seventh_proto::roster::Entry { id: 4, name: "Ana".into(), look: Default::default(), money: 0, xp: 0, manner: Default::default() });
        net.party = Some(Party { group: Some(Group { id: 1, name: "Nord".into(), chief: 4, members: vec![], invited: vec![] }), ..Party::default() });
        net.crew = Some(Crew { most: 8, base });
        net
    }

    fn said(d: &mut Desk) -> Vec<Value> {
        d.take_out().into_iter().filter_map(|t| if let Tell::Say(s) = t { serde_json::from_str(&s).ok() } else { None }).collect()
    }

    #[test]
    fn it_opens_with_a_base_and_shuts_without() {
        let (mut t, mut d, mut out) = (Tablet::default(), Desk::new(), vec![]);
        d.ready_for_test();
        open();
        t.step(0, &net(0), &mut d, &mut out);
        assert_eq!(d.mode(), Mode::None);
        open();
        t.step(0, &net(3), &mut d, &mut out);
        t.step(1, &net(3), &mut d, &mut out);
        assert_eq!(d.mode(), Mode::Tablet);
        let all = said(&mut d);
        let party: Vec<&Value> = all.iter().filter(|v| v["push"] == "party").collect();
        assert_eq!((party.len(), &party[0]["party"]["most"]), (1, &Value::from(8)), "once: nothing changed");
        t.step(2, &net(0), &mut d, &mut out);
        assert_eq!(d.mode(), Mode::None);
    }

    #[test]
    fn what_it_asks_goes_to_the_routes_there_are_and_each_answer_to_its_question() {
        let (mut t, mut d, mut out, mut net) = (Tablet::default(), Desk::new(), vec![], net(3));
        d.ready_for_test();
        d.show(Mode::Tablet);
        assert!(t.ask(1, "admin.money".into(), &Value::Null, 0).is_err() && t.ask(1, "group.dance".into(), &Value::Null, 0).is_err());
        t.ask(5, "tab.unlock".into(), &serde_json::json!({ "perk": "storage", "level": 1 }), 0).unwrap();
        t.ask(6, "group.invite".into(), &serde_json::json!({ "name": "Zoé" }), 0).unwrap();
        t.ask(7, "crew".into(), &Value::Null, 0).unwrap();
        t.step(0, &net, &mut d, &mut out);
        let [Outgoing::Call(call), Outgoing::Ask { number, ask }, Outgoing::Call(_)] = &out[..] else { panic!("{out:?}") };
        assert_eq!((call.route.as_str(), ask), ("tab.unlock", &Ask::Group(GroupAsk::Invite { name: "Zoé".into() })));
        let says = |number, ok, body: &str| Says { number, ok, body: body.into() };
        net.tablet.push_back((1, says(call.number, false, "est: il faut la réputation « Connus ».")));
        net.tablet.push_back((2, says(*number, false, "group: full")));
        net.tablet.push_back((3, says(0, true, "")));
        said(&mut d);
        t.step(1, &net, &mut d, &mut out);
        t.step(2, &net, &mut d, &mut out);
        t.step(WAITS_MS, &net, &mut d, &mut out);
        let all = said(&mut d);
        let errors: Vec<(u64, &str)> = all.iter().filter_map(|v| Some((v["n"].as_u64()?, v["error"].as_str()?))).collect();
        assert_eq!(errors[..2], [(5, "Il faut la réputation « Connus »."), (6, crate::hub::FULL)]);
        assert_eq!(errors[2].0, 7, "never answered");
        assert_eq!(all.iter().filter(|v| v["push"] == "stirs").count(), 1);
    }
}
