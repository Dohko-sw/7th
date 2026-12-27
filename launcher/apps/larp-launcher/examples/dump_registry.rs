//! Prints the shared setting registry one line per setting (for writing UI text).
use larp_settings_core::registry::{Kind, REGISTRY, Tier};
fn main() {
    for d in REGISTRY.iter() {
        let kind = match d.kind {
            Kind::Bool => "bool".to_string(),
            Kind::Enum(c) => format!("enum[{}]", c.iter().map(|c| c.text).collect::<Vec<_>>().join("|")),
            Kind::IntRange { min, max, step, unit } => format!("int {min}..{max} step {step} {unit}"),
            Kind::FloatStep { values } => format!("float {values:?}"),
            Kind::Text => "text".to_string(),
        };
        let tier = match d.tier { Tier::Standard => "std", Tier::Experimental => "exp", Tier::RawBlock => "raw" };
        println!("{:?}\t{:?}\t{}\t{}.{}\t{}\tdefault={}\t{}\twhen={:?}", d.tab, d.id, tier, d.section, d.key, d.label, d.default, kind, d.when);
    }
}
