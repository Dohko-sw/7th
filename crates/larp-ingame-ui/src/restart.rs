use crate::settings::{IdSet, SettingId, Settings};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PendingSet(IdSet);

impl PendingSet {
    pub fn contains(self, id: SettingId) -> bool {
        self.0.contains(id)
    }

    pub fn count(self) -> u32 {
        self.0.len()
    }

    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(self) -> impl Iterator<Item = SettingId> {
        self.0.iter()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestartTracker {
    applied: Settings,
}

impl RestartTracker {
    pub fn new(boot: Settings) -> Self {
        Self { applied: boot }
    }

    pub fn applied(&self) -> &Settings {
        &self.applied
    }

    pub fn mark_applied(&mut self, id: SettingId, value: u16) {
        self.applied.set(id, value);
    }

    /// Takes `id` as applied the way `current` holds it, a choice the sheet cannot show included.
    pub fn adopt(&mut self, id: SettingId, current: &Settings) {
        self.applied = match current.known(id) {
            Some(v) => self.applied.with(id, v),
            None => self.applied.with_unknown(id),
        };
    }

    /// Bundle diagnostics report the running choices. A native live edit may be newer than
    /// the last F10 snapshot, while a saved restart-only edit has not reached the renderer.
    pub fn running(&self, held: Settings, when: impl Fn(SettingId) -> crate::settings::When) -> Settings {
        SettingId::ALL.into_iter().fold(held, |settings, id| {
            if when(id) == crate::settings::When::Start {
                match self.applied.known(id) {
                    Some(v) => settings.with(id, v),
                    None => settings.with_unknown(id),
                }
            } else { settings }
        })
    }

    pub fn pending(&self, current: &Settings) -> PendingSet {
        PendingSet(SettingId::ALL.into_iter().filter(|&id| current.known(id) != self.applied.known(id)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::value;

    #[test]
    fn bundle_reports_running_start_values_and_live_external_edits() {
        let boot = Settings::defaults();
        let tracker = RestartTracker::new(boot);
        let held = boot.with(SettingId::Hdr, value::ON).with(SettingId::Vsync, value::ON);
        let runtime = tracker.running(held, |id| id.spec().when);
        assert_eq!(runtime.known(SettingId::Hdr), Some(value::OFF));
        assert_eq!(runtime.known(SettingId::Vsync), Some(value::ON));
    }

    #[test]
    fn a_change_put_back_to_the_running_value_is_no_longer_pending() {
        let boot = Settings::defaults();
        let r = RestartTracker::new(boot);
        let mut now = boot;
        now.set(SettingId::RtQuality, value::RT_AUTO);
        let p = r.pending(&now);
        assert_eq!(p.count(), 1);
        assert!(p.contains(SettingId::RtQuality));
        now.set(SettingId::RtQuality, boot.get(SettingId::RtQuality));
        assert!(r.pending(&now).is_empty());
    }

    #[test]
    fn confirmed_live_applies_never_ask_for_a_restart() {
        let boot = Settings::defaults();
        let mut r = RestartTracker::new(boot);
        let now = boot
            .with(SettingId::Sharpening, 4)
            .with(SettingId::Upscaler, 2);
        r.mark_applied(SettingId::Sharpening, 4);
        r.mark_applied(SettingId::Upscaler, 2);
        assert!(r.pending(&now).is_empty());
    }

    #[test]
    fn returning_to_the_boot_value_after_a_live_apply_is_pending_when_it_cannot_apply_live() {
        let boot = Settings::defaults().with(SettingId::Sharpening, 1);
        let mut r = RestartTracker::new(boot);
        r.mark_applied(SettingId::Sharpening, 2);
        assert_eq!(r.applied().get(SettingId::Sharpening), 2);
        let back = boot.with(SettingId::Sharpening, 1);
        assert_eq!(r.pending(&back).count(), 1);
        assert!(r.pending(&back).contains(SettingId::Sharpening));
    }
}
