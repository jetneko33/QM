//! The material catalogue the sample marketplace trades in.
//!
//! Prices here are *base* figures used to generate placeholder store listings.
//! They are not market data.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Cement,
    Steel,
    Masonry,
    Aggregates,
    Timber,
    Fasteners,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Material {
    pub id: &'static str,
    pub name: &'static str,
    pub spec: &'static str,
    pub unit: &'static str,
    pub group: Group,
    /// Base price in pesos per unit, before store-level variation.
    pub base_price: i64,
    /// Shipping weight in kilograms per unit.
    pub weight_kg: f64,
    /// Quantity used by the "sample list" in the UI (0 = not in the sample).
    pub sample_qty: f64,
    /// Suggested stepper increment in the UI.
    pub step: f64,
}

pub const MATERIALS: &[Material] = &[
    Material {
        id: "cement",
        name: "Portland cement",
        spec: "40 kg bag",
        unit: "bag",
        group: Group::Cement,
        base_price: 275,
        weight_kg: 40.0,
        sample_qty: 60.0,
        step: 5.0,
    },
    Material {
        id: "rebar10",
        name: "Deformed bar 10 mm",
        spec: "6 m length",
        unit: "pc",
        group: Group::Steel,
        base_price: 195,
        weight_kg: 3.7,
        sample_qty: 100.0,
        step: 10.0,
    },
    Material {
        id: "rebar12",
        name: "Deformed bar 12 mm",
        spec: "6 m length",
        unit: "pc",
        group: Group::Steel,
        base_price: 285,
        weight_kg: 5.3,
        sample_qty: 60.0,
        step: 10.0,
    },
    Material {
        id: "rebar16",
        name: "Deformed bar 16 mm",
        spec: "6 m length",
        unit: "pc",
        group: Group::Steel,
        base_price: 500,
        weight_kg: 9.5,
        sample_qty: 0.0,
        step: 10.0,
    },
    Material {
        id: "chb4",
        name: "Hollow block (CHB)",
        spec: "4 in",
        unit: "pc",
        group: Group::Masonry,
        base_price: 17,
        weight_kg: 7.0,
        sample_qty: 400.0,
        step: 50.0,
    },
    Material {
        id: "chb6",
        name: "Hollow block (CHB)",
        spec: "6 in",
        unit: "pc",
        group: Group::Masonry,
        base_price: 26,
        weight_kg: 11.0,
        sample_qty: 0.0,
        step: 50.0,
    },
    Material {
        id: "sand",
        name: "Washed sand",
        spec: "per cubic metre",
        unit: "m³",
        group: Group::Aggregates,
        base_price: 1450,
        weight_kg: 1600.0,
        sample_qty: 6.0,
        step: 1.0,
    },
    Material {
        id: "gravel",
        name: "Gravel",
        spec: "3/4 in, per cubic metre",
        unit: "m³",
        group: Group::Aggregates,
        base_price: 1650,
        weight_kg: 1500.0,
        sample_qty: 6.0,
        step: 1.0,
    },
    Material {
        id: "plywood",
        name: "Ordinary plywood",
        spec: "1/2 in, 4 × 8 ft",
        unit: "sheet",
        group: Group::Timber,
        base_price: 720,
        weight_kg: 14.0,
        sample_qty: 12.0,
        step: 2.0,
    },
    Material {
        id: "tiewire",
        name: "G.I. tie wire",
        spec: "#16, per kg",
        unit: "kg",
        group: Group::Fasteners,
        base_price: 105,
        weight_kg: 1.0,
        sample_qty: 15.0,
        step: 5.0,
    },
    Material {
        id: "nails",
        name: "Common wire nails",
        spec: "2 in, per kg",
        unit: "kg",
        group: Group::Fasteners,
        base_price: 88,
        weight_kg: 1.0,
        sample_qty: 10.0,
        step: 5.0,
    },
];

pub fn find(id: &str) -> Option<&'static Material> {
    MATERIALS.iter().find(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_data_is_sane() {
        let ids: HashSet<_> = MATERIALS.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), MATERIALS.len());
        for m in MATERIALS {
            assert!(m.base_price > 0 && m.weight_kg > 0.0 && m.step > 0.0, "{}", m.id);
            assert_eq!(find(m.id).map(|f| f.id), Some(m.id));
        }
        assert!(find("unobtainium").is_none());
    }
}
