//! A deterministic, procedurally generated set of *placeholder* hardware stores.
//!
//! The world is divided into small grid cells. Each cell's contents are derived
//! only from its grid coordinates, so the same place always has the same stores,
//! no matter which viewport or pin asked for them. Nothing here is real data:
//! names, positions, prices and delivery terms are all generated.
//!
//! Stores are placed without any knowledge of land or water, so a few may fall
//! in a bay or a river. A real supplier feed replaces this module later.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::catalog::{self, Group};
use crate::geo::{haversine_km, BBox, LatLng};

/// Grid cell size in degrees (about 2.8 km at Philippine latitudes).
pub const CELL_DEG: f64 = 0.025;
/// Upper bound on cells scanned for one request.
pub const MAX_CELLS: i64 = 2_500;
const WORLD_SEED: u64 = 0x50_49_4E_53_49_54_45; // fixed seed: changing it regenerates every placeholder store

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StoreKind {
    General,
    Builders,
    Steel,
    Aggregates,
    Lumber,
}

impl StoreKind {
    pub fn label(self) -> &'static str {
        match self {
            StoreKind::General => "General hardware",
            StoreKind::Builders => "Builders' supply",
            StoreKind::Steel => "Steel and rebar",
            StoreKind::Aggregates => "Sand, gravel and blocks",
            StoreKind::Lumber => "Lumber and plywood",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DeliveryPolicy {
    pub delivers: bool,
    /// Farthest road distance, in km, the store will deliver to.
    pub max_km: f64,
    /// Extra fraction added to the hauling fee (0.08 = +8%).
    pub surcharge: f64,
    /// Merchandise total, in pesos, above which delivery is free (if any).
    pub free_min: Option<i64>,
    /// Free delivery only applies within this road distance.
    pub free_within_km: f64,
    /// Free delivery only applies to loads up to this weight, in kilograms.
    pub free_max_kg: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Store {
    pub id: String,
    pub name: String,
    pub kind: StoreKind,
    pub kind_label: &'static str,
    pub lat: f64,
    pub lng: f64,
    /// Listed unit price in pesos, by material id. Items the store doesn't list are absent.
    pub prices: BTreeMap<&'static str, i64>,
    pub delivery: DeliveryPolicy,
}

impl Store {
    pub fn position(&self) -> LatLng {
        LatLng::new(self.lat, self.lng)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct NearStore {
    #[serde(flatten)]
    pub store: Store,
    pub straight_km: f64,
    pub road_km: f64,
}

// ---------------------------------------------------------------------------
// Deterministic random numbers (splitmix64). No external crate, stable output.
// ---------------------------------------------------------------------------

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.next_f64() < p
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next_u64() % items.len() as u64) as usize]
    }
}

fn cell_seed(row: i64, col: i64) -> u64 {
    let mixed = WORLD_SEED
        ^ (row as u64).wrapping_mul(0x9E37_79B1_85EB_CA87)
        ^ (col as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    Rng::new(mixed).next_u64()
}

// ---------------------------------------------------------------------------
// Store generation
// ---------------------------------------------------------------------------

const PREFIXES: &[&str] = &[
    "Corner", "Highway", "Riverside", "Poblacion", "Westgate", "Eastside", "Lakeview",
    "Hillcrest", "Crossroads", "Main Street", "Provincial", "Barangay", "Southpoint",
    "Northfield", "Central", "Greenfield", "Bayview", "Uptown", "Old Town", "Junction",
];

fn suffixes(kind: StoreKind) -> &'static [&'static str] {
    match kind {
        StoreKind::General => &["Hardware", "Hardware & Supply", "Hardware Center", "Trading"],
        StoreKind::Builders => &["Builders' Supply", "Construction Supply", "Building Materials", "Builders Depot"],
        StoreKind::Steel => &["Steel & Rebar", "Steel Center", "Rebar & Wire", "Iron Works Supply"],
        StoreKind::Aggregates => &["Sand & Gravel", "Aggregates Yard", "Blocks & Aggregates", "Block Factory"],
        StoreKind::Lumber => &["Lumber & Plywood", "Lumber Yard", "Timber & Boards", "Wood Supply"],
    }
}

fn pick_kind(rng: &mut Rng) -> StoreKind {
    let u = rng.next_f64();
    if u < 0.35 {
        StoreKind::General
    } else if u < 0.55 {
        StoreKind::Builders
    } else if u < 0.70 {
        StoreKind::Steel
    } else if u < 0.85 {
        StoreKind::Aggregates
    } else {
        StoreKind::Lumber
    }
}

/// Chance that a store of this kind lists a given material.
fn carry_probability(kind: StoreKind, group: Group, id: &str) -> f64 {
    match kind {
        StoreKind::Builders => 0.95,
        StoreKind::General => match group {
            Group::Cement => 0.95,
            Group::Steel => {
                if id == "rebar16" {
                    0.6
                } else {
                    0.85
                }
            }
            Group::Masonry => 0.7,
            Group::Aggregates => 0.3,
            Group::Timber => 0.6,
            Group::Fasteners => 0.97,
        },
        StoreKind::Steel => match group {
            Group::Steel => 1.0,
            Group::Fasteners => 0.95,
            Group::Cement => 0.25,
            _ => 0.04,
        },
        StoreKind::Aggregates => match group {
            Group::Aggregates | Group::Masonry => 1.0,
            Group::Cement => 0.7,
            _ => 0.03,
        },
        StoreKind::Lumber => match group {
            Group::Timber => 1.0,
            Group::Fasteners => 0.9,
            Group::Cement => 0.1,
            _ => 0.03,
        },
    }
}

fn kind_factor(kind: StoreKind) -> f64 {
    match kind {
        StoreKind::Builders => 0.99,
        StoreKind::General => 1.05,
        StoreKind::Steel => 0.96,
        StoreKind::Aggregates => 0.94,
        StoreKind::Lumber => 0.97,
    }
}

fn round_price(p: f64) -> i64 {
    if p >= 100.0 {
        ((p / 5.0).round() * 5.0) as i64
    } else {
        (p.round() as i64).max(1)
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn make_delivery(rng: &mut Rng, kind: StoreKind) -> DeliveryPolicy {
    let (p_deliver, lo, hi) = match kind {
        StoreKind::Builders => (0.92, 12.0, 30.0),
        StoreKind::General => (0.70, 5.0, 15.0),
        StoreKind::Steel => (0.85, 10.0, 35.0),
        StoreKind::Aggregates => (0.95, 10.0, 30.0),
        StoreKind::Lumber => (0.75, 8.0, 22.0),
    };
    // Draw every value unconditionally so the random stream stays stable.
    let delivers = rng.chance(p_deliver);
    let max_km = rng.range(lo, hi);
    let has_surcharge = rng.chance(0.4);
    let surcharge = rng.range(0.03, 0.12);
    let has_free = rng.chance(0.4);
    let free_min = rng.range(12_000.0, 45_000.0);
    let free_km = rng.range(4.0, 12.0);
    let free_kg = rng.range(2_000.0, 8_000.0);
    DeliveryPolicy {
        delivers,
        max_km: round1(max_km),
        surcharge: if has_surcharge { round2(surcharge) } else { 0.0 },
        free_min: has_free.then(|| (free_min / 500.0).round() as i64 * 500),
        free_within_km: round1(free_km),
        free_max_kg: (free_kg / 500.0).round() * 500.0,
    }
}

fn make_store(rng: &mut Rng, row: i64, col: i64, k: usize) -> Store {
    let lat = (row as f64 + rng.next_f64()) * CELL_DEG;
    let lng = (col as f64 + rng.next_f64()) * CELL_DEG;
    let kind = pick_kind(rng);
    let name = format!("{} {}", rng.pick(PREFIXES), rng.pick(suffixes(kind)));
    let area_markup = rng.range(0.97, 1.05);

    let mut prices = BTreeMap::new();
    for m in catalog::MATERIALS {
        let carries = rng.next_f64() < carry_probability(kind, m.group, m.id);
        let noise = rng.range(-0.06, 0.06);
        if carries {
            let factor = kind_factor(kind) * area_markup * (1.0 + noise);
            prices.insert(m.id, round_price(m.base_price as f64 * factor));
        }
    }
    if prices.is_empty() {
        prices.insert("nails", round_price(88.0 * kind_factor(kind)));
    }

    let delivery = make_delivery(rng, kind);
    Store {
        id: format!("s{row}x{col}n{k}"),
        name,
        kind,
        kind_label: kind.label(),
        lat,
        lng,
        prices,
        delivery,
    }
}

fn stores_in_cell(row: i64, col: i64) -> Vec<Store> {
    let mut rng = Rng::new(cell_seed(row, col));
    let u = rng.next_f64();
    let n = if u < 0.52 {
        0
    } else if u < 0.88 {
        1
    } else if u < 0.98 {
        2
    } else {
        3
    };
    (0..n).map(|k| make_store(&mut rng, row, col, k)).collect()
}

/// Number of grid cells a bounding box covers.
pub fn cell_count(b: BBox) -> i64 {
    let rows = (b.north / CELL_DEG).floor() as i64 - (b.south / CELL_DEG).floor() as i64 + 1;
    let cols = (b.east / CELL_DEG).floor() as i64 - (b.west / CELL_DEG).floor() as i64 + 1;
    rows * cols
}

/// All placeholder stores inside a bounding box. Returns nothing for oversized boxes.
pub fn stores_in_bbox(b: BBox) -> Vec<Store> {
    if !b.is_valid() || cell_count(b) > MAX_CELLS {
        return Vec::new();
    }
    let r0 = (b.south / CELL_DEG).floor() as i64;
    let r1 = (b.north / CELL_DEG).floor() as i64;
    let c0 = (b.west / CELL_DEG).floor() as i64;
    let c1 = (b.east / CELL_DEG).floor() as i64;
    let mut out = Vec::new();
    for row in r0..=r1 {
        for col in c0..=c1 {
            for s in stores_in_cell(row, col) {
                if b.contains(s.position()) {
                    out.push(s);
                }
            }
        }
    }
    out
}

/// The `limit` nearest stores within `radius_km` of `center`, nearest first,
/// plus how many stores fall inside the radius in total.
pub fn stores_near(
    center: LatLng,
    radius_km: f64,
    road_factor: f64,
    limit: usize,
) -> (Vec<NearStore>, usize) {
    let mut found: Vec<NearStore> = stores_in_bbox(BBox::around(center, radius_km))
        .into_iter()
        .filter_map(|store| {
            let straight = haversine_km(center, store.position());
            (straight <= radius_km).then(|| NearStore {
                road_km: round1(straight * road_factor),
                straight_km: round1(straight),
                store,
            })
        })
        .collect();
    found.sort_by(|a, b| {
        a.straight_km
            .partial_cmp(&b.straight_km)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.store.id.cmp(&b.store.id))
    });
    let total = found.len();
    found.truncate(limit);
    (found, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manila() -> LatLng {
        LatLng::new(14.5995, 120.9842)
    }

    #[test]
    fn the_same_place_always_has_the_same_stores() {
        let b = BBox::around(manila(), 8.0);
        let a = stores_in_bbox(b);
        let c = stores_in_bbox(b);
        assert!(!a.is_empty());
        assert_eq!(a.len(), c.len());
        for (x, y) in a.iter().zip(&c) {
            assert_eq!(x.id, y.id);
            assert_eq!(x.name, y.name);
            assert_eq!(x.prices, y.prices);
        }
    }

    #[test]
    fn a_smaller_view_sees_a_subset_of_the_same_stores() {
        let big = stores_in_bbox(BBox::around(manila(), 10.0));
        let small = stores_in_bbox(BBox::around(manila(), 4.0));
        assert!(!small.is_empty());
        for s in &small {
            let twin = big.iter().find(|b| b.id == s.id).expect("store missing from larger view");
            assert_eq!(twin.prices, s.prices);
        }
    }

    #[test]
    fn every_store_lists_something_and_sits_inside_the_box() {
        let b = BBox::around(manila(), 12.0);
        for s in stores_in_bbox(b) {
            assert!(!s.prices.is_empty(), "{} lists nothing", s.id);
            assert!(b.contains(s.position()));
            assert!(s.prices.values().all(|p| *p > 0));
        }
    }

    #[test]
    fn stores_near_is_sorted_limited_and_within_radius() {
        let (list, total) = stores_near(manila(), 10.0, 1.35, 12);
        assert!(list.len() <= 12 && total >= list.len());
        assert!(list.len() >= 5, "expected a usable number of stores, got {}", list.len());
        for w in list.windows(2) {
            assert!(w[0].straight_km <= w[1].straight_km);
        }
        assert!(list.iter().all(|s| s.straight_km <= 10.0));
        assert!(list.iter().all(|s| s.road_km >= s.straight_km));
    }

    #[test]
    fn oversized_boxes_return_nothing() {
        let b = BBox { south: 10.0, west: 118.0, north: 16.0, east: 124.0 };
        assert!(stores_in_bbox(b).is_empty());
    }

    #[test]
    fn negative_coordinates_work() {
        let b = BBox::around(LatLng::new(-33.87, -70.65), 6.0);
        assert!(!stores_in_bbox(b).is_empty());
    }
}
