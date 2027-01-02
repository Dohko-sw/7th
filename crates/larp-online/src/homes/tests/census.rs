//! The survey of the map's own interiors.

use super::*;
use crate::homes::census::{keys, Census};
use crate::homes::studio::tests::{folder, leaves};
use crate::house::rooms::Room;
use crate::house::{Inside, Interior};
use crate::natives::MapDoor;
use std::path::Path;

fn place(model: u64, x: f32) -> Interior {
    Interior { slot: x as u32, model, at: [x, 0.0, 9.0], ready: false }
}

/// A street outside, a room of 5 by 4, and a cupboard.
fn flat() -> Option<Inside> {
    let room = |max| Room { name: 5, flags: 0, min: [0.0; 3], max };
    Some(Inside { rooms: vec![room([90.0, 90.0, 9.0]), room([5.0, 4.0, 2.6]), room([0.8, 0.8, 2.6])], ..Inside::default() })
}

fn survey(dir: &Path) -> Run {
    let mut r = Run::new(true);
    leaves(1);
    r.g.ground = Some(9.0);
    r.h.census = Census::pretend(dir.to_path_buf());
    r.g.map_doors = vec![MapDoor { id: 0xAB, at: [201.0, 1.0, 9.0], flags: MapDoor::LOCKED }];
    r.g.interiors = vec![(place(1, 200.0), flat()), (place(1, 500.0), flat()), (place(2, 900.0), None)];
    r
}

fn lines(dir: &Path, name: &str) -> Vec<serde_json::Value> {
    let text = std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn pictures(dir: &Path) -> usize {
    std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "jpg")).count()
}

#[test]
fn every_interior_is_visited_once_and_the_player_comes_back() {
    let dir = folder("census");
    let mut r = survey(&dir);
    let me = r.g.player.unwrap();
    let from = r.g.coords[&me];
    wish(Wish::Census);
    r.frame();
    assert!(is_shooting() && r.h.draws() && keys(b"W") && lines(&dir, "list.jsonl").len() == 3);
    r.until("the first two", |_| lines(&dir, "visited.jsonl").len() == 2);
    let seen = lines(&dir, "visited.jsonl");
    assert_eq!((seen[0]["at"][0].as_f64(), seen[0]["photos"].as_u64()), (Some(200.0), Some(1)), "the cupboard is no room");
    assert_eq!((seen[0]["rooms"].as_array().unwrap().len(), seen[0]["doors"][0]["id"].as_str()), (3, Some("00000000000000ab")));
    assert_eq!((seen[1]["photos"].as_u64(), seen[1]["doors"].as_array().unwrap().len()), (Some(0), 0), "the same again");

    // Stopped: the player is back, and what is left is for the next time.
    assert!(keys(&[crate::menu::vk::ESCAPE]));
    r.frame();
    assert!(!r.h.census.is_on() && !is_shooting() && !keys(b"W") && r.g.shot.is_none());
    let trip = r.h.trip.take().unwrap();
    assert!((trip[0] - from[0]).abs() < 0.1 && (trip[2] - from[2]).abs() < 0.1);
    assert!(r.g.hidden.last() == Some(&(me, false)) && !r.g.frozen.contains(&me));
    r.h.census = Census::pretend(dir.clone());
    wish(Wish::Census);
    r.until("the last", |r| !r.h.census.is_on() && r.h.trip.is_some());
    let seen = lines(&dir, "visited.jsonl");
    assert!(seen.len() == 3 && seen[2]["ready"] == false && lines(&dir, "list.jsonl").len() == 3);
    r.until("the picture", |_| pictures(&dir) == 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_lost_connection_ends_it_and_who_is_no_administrator_has_none() {
    let dir = folder("census-lost");
    let mut r = survey(&dir);
    wish(Wish::Census);
    r.frame();
    r.h.lost();
    r.frame();
    assert!(!r.h.census.is_on() && !is_shooting() && !r.g.hidden.last().unwrap().1);
    std::fs::remove_dir_all(&dir).unwrap();
    drop(r);
    let mut r = Run::new(false);
    wish(Wish::Census);
    r.frame();
    assert!(!r.h.census.is_on());
}

#[test]
fn the_list_alone_is_written_without_a_word_for_an_administrator() {
    let dir = folder("census-list");
    let mut r = survey(&dir);
    r.frames(2_000);
    assert!(lines(&dir, "list.jsonl").len() == 3 && !r.h.census.is_on() && !dir.join("visited.jsonl").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
