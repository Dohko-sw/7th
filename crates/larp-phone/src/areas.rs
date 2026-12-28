//! Whose the pointer is, over a page that has the whole window: the page says which parts of it are
//! its own (`ui.areas`), and the rest is the game's.

/// The most parts a page has.
const MOST: usize = 64;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Areas {
    /// Left, top, width, height, in the window's pixels.
    own: Vec<[i32; 4]>,
    typing: bool,
    shown: bool,
    /// Whose the button is since it was pressed: a drag stays whose it began.
    held: Option<bool>,
}

impl Areas {
    /// Whether it was the page's word on its parts, kept here.
    pub fn hears(&mut self, said: &str) -> bool {
        if !said.contains("\"ui.areas\"") {
            return false;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(said) else { return false };
        if v["route"] != "ui.areas" {
            return false;
        }
        let one = |a: &serde_json::Value| {
            let mut n = a.as_array()?.iter().map(|n| n.as_f64().map(|n| n.round() as i32));
            Some([n.next()??, n.next()??, n.next()??, n.next()??])
        };
        let all = v["data"]["areas"].as_array();
        self.own = all.map(|a| a.iter().take(MOST).filter_map(one).collect()).unwrap_or_default();
        self.typing = v["data"]["typing"].as_bool().unwrap_or(false);
        true
    }

    pub fn show(&mut self, on: bool) {
        self.shown = on;
        if !on {
            self.held = None;
        }
    }

    /// Whether the pointer is the page's, there, its left button down or not. To be asked once
    /// each time the pointer is looked at.
    pub fn wants(&mut self, x: i32, y: i32, down: bool) -> bool {
        let over = self.shown && self.own.iter().any(|&[l, t, w, h]| x >= l && y >= t && x < l.saturating_add(w) && y < t.saturating_add(h));
        if !down {
            self.held = None;
            return over;
        }
        *self.held.get_or_insert(over)
    }

    /// Whether what is typed goes in one of the page's fields.
    pub fn typing(&self) -> bool {
        self.shown && self.typing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_stays_whose_it_began() {
        let mut a = Areas::default();
        assert!(!a.hears(r#"{"n":0,"route":"do","data":{"text":"\"ui.areas\""}}"#));
        assert!(a.hears(r#"{"n":0,"route":"ui.areas","data":{"areas":[[0,900,1920,180],[1500.4,80,400,300]],"typing":true}}"#));
        assert!(!a.wants(10, 950, false) && !a.typing(), "not shown yet");
        a.show(true);
        assert!(a.typing() && a.wants(10, 950, false) && a.wants(1500, 80, false) && !a.wants(1499, 80, false));
        assert!(!a.wants(10, 899, true) && !a.wants(10, 950, true), "begun over the game: not the page's on the way");
        assert!(a.wants(10, 950, false) && a.wants(10, 950, true) && a.wants(10, 10, true));
        assert!(!a.wants(10, 10, false));
        assert!(a.hears(r#"{"route":"ui.areas","data":{"areas":[["x"],[1,2,3],7]}}"#));
        assert!(!a.wants(10, 950, false) && !a.typing(), "what is not a part is none");
    }
}
