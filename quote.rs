//! Automatic quotation: landed cost (materials + hauling) across nearby stores,
//! with single-store and split-order options ranked by what the buyer values.
//!
//! The split search is exact over store subsets (up to `max_stops` stores out of
//! the nearest dozen) and refines each subset's item assignment by local search,
//! because hauling fees and free-delivery thresholds depend on what ends up where.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::catalog::{self, Material};
use crate::geo::LatLng;
use crate::world::{self, NearStore};

pub const MAX_CANDIDATES: usize = 12;
pub const MAX_OPTIONS: usize = 5;
pub const MAX_ITEMS: usize = 30;
pub const DEFAULT_ROAD_FACTOR: f64 = 1.35;
pub const DEFAULT_OWN_COST_PER_KM: f64 = 15.0;
pub const DEFAULT_OWN_CAPACITY_KG: f64 = 1500.0;
/// In "Either" mode, loads needing more own-vehicle trips than this are delivered.
pub const MAX_PICKUP_TRIPS: u32 = 3;

// ---------------------------------------------------------------------------
// Request
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Cost,
    Balanced,
    Nearest,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryMode {
    Deliver,
    Pickup,
    Either,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LineInput {
    pub id: String,
    pub qty: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AssumptionsInput {
    pub road_factor: Option<f64>,
    pub own_cost_per_km: Option<f64>,
    pub own_capacity_kg: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuoteRequest {
    pub site: LatLng,
    pub radius_km: f64,
    pub items: Vec<LineInput>,
    pub priority: Priority,
    pub delivery: DeliveryMode,
    pub allow_split: bool,
    #[serde(default)]
    pub max_stops: Option<usize>,
    #[serde(default)]
    pub assumptions: AssumptionsInput,
}

#[derive(Debug)]
pub struct QuoteError(pub String);

impl std::fmt::Display for QuoteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for QuoteError {}

// ---------------------------------------------------------------------------
// Response
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Truck {
    pub name: &'static str,
    pub capacity_kg: f64,
    pub base: f64,
    pub per_km: f64,
}

/// Sample hauling rates. `per_km` is charged on one-way road distance and
/// already includes the return leg.
pub const TRUCKS: [Truck; 4] = [
    Truck { name: "multicab", capacity_kg: 800.0, base: 500.0, per_km: 18.0 },
    Truck { name: "small truck", capacity_kg: 3_000.0, base: 1_200.0, per_km: 28.0 },
    Truck { name: "6-wheeler", capacity_kg: 8_000.0, base: 3_000.0, per_km: 48.0 },
    Truck { name: "10-wheeler", capacity_kg: 15_000.0, base: 5_200.0, per_km: 75.0 },
];

#[derive(Debug, Clone, Serialize)]
pub struct Assumptions {
    pub road_factor: f64,
    pub own_cost_per_km: f64,
    pub own_capacity_kg: f64,
    pub trucks: Vec<Truck>,
    /// Pesos of penalty per kilometre of road distance, summed over stops.
    pub rank_per_km: f64,
    /// Pesos of penalty per additional supplier.
    pub rank_per_extra_stop: f64,
}

impl Assumptions {
    fn resolve(input: &AssumptionsInput, priority: Priority) -> Self {
        let pick = |v: Option<f64>, lo: f64, hi: f64, default: f64| match v {
            Some(x) if x.is_finite() => x.clamp(lo, hi),
            _ => default,
        };
        let (rank_per_km, rank_per_extra_stop) = match priority {
            Priority::Cost => (0.0, 0.0),
            Priority::Balanced => (6.0, 300.0),
            Priority::Nearest => (100_000.0, 300.0),
        };
        Self {
            road_factor: pick(input.road_factor, 1.0, 2.5, DEFAULT_ROAD_FACTOR),
            own_cost_per_km: pick(input.own_cost_per_km, 0.0, 200.0, DEFAULT_OWN_COST_PER_KM),
            own_capacity_kg: pick(input.own_capacity_kg, 100.0, 20_000.0, DEFAULT_OWN_CAPACITY_KG),
            trucks: TRUCKS.to_vec(),
            rank_per_km,
            rank_per_extra_stop,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LineQuote {
    pub item_id: &'static str,
    pub name: &'static str,
    pub spec: &'static str,
    pub unit: &'static str,
    pub qty: f64,
    pub unit_price: i64,
    pub line_total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fulfilment {
    /// "delivery" or "pickup".
    pub method: &'static str,
    pub vehicle: String,
    pub trips: u32,
    pub fee: i64,
    pub free_delivery: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StopQuote {
    pub store_id: String,
    pub store_name: String,
    pub store_kind: &'static str,
    pub lat: f64,
    pub lng: f64,
    pub road_km: f64,
    pub lines: Vec<LineQuote>,
    pub materials: i64,
    pub weight_kg: f64,
    pub fulfilment: Fulfilment,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuoteOption {
    pub id: String,
    pub rank: usize,
    /// "single" or "split".
    pub kind: &'static str,
    pub stops: Vec<StopQuote>,
    pub materials_total: i64,
    pub delivery_total: i64,
    pub landed_total: i64,
    pub road_km_total: f64,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnavailableItem {
    pub id: &'static str,
    pub name: &'static str,
    pub spec: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExcludedStore {
    pub store_id: String,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuoteResponse {
    pub compared_stores: usize,
    pub stores_in_radius: usize,
    pub options: Vec<QuoteOption>,
    pub unavailable: Vec<UnavailableItem>,
    pub excluded: Vec<ExcludedStore>,
    /// What the materials would cost if every item came from its cheapest
    /// listing, ignoring hauling and trips. A floor, not a real option.
    pub cheapest_listed_total: Option<i64>,
    pub assumptions: Assumptions,
    pub notes: Vec<String>,
}

// ---------------------------------------------------------------------------
// Internals
// ---------------------------------------------------------------------------

struct Need {
    mat: &'static Material,
    qty: f64,
}

struct Cand<'a> {
    ns: &'a NearStore,
    /// Listed unit price for each need, in the same order as `needs`.
    prices: Vec<Option<i64>>,
    can_deliver: bool,
}

pub fn peso(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{}₱{}", if n < 0 { "-" } else { "" }, out)
}

fn trips_phrase(n: u32) -> String {
    if n == 1 {
        "1 trip".to_string()
    } else {
        format!("{n} trips")
    }
}

/// Cheapest truck combination for a load. Returns (truck, trips, cost before surcharge).
pub fn plan_truck(weight_kg: f64, km: f64) -> (Truck, u32, f64) {
    let mut best: Option<(Truck, u32, f64)> = None;
    for t in TRUCKS {
        let trips = ((weight_kg / t.capacity_kg).ceil() as u32).max(1);
        let cost = trips as f64 * (t.base + t.per_km * km);
        if best.is_none_or(|b| cost < b.2 - 1e-9) {
            best = Some((t, trips, cost));
        }
    }
    best.expect("TRUCKS is not empty")
}

fn resolve_needs(items: &[LineInput]) -> Result<Vec<Need>, QuoteError> {
    let mut needs: Vec<Need> = Vec::new();
    for line in items {
        let mat = catalog::find(&line.id)
            .ok_or_else(|| QuoteError(format!("Unknown material '{}'.", line.id)))?;
        if !line.qty.is_finite() || line.qty < 0.0 || line.qty > 1_000_000.0 {
            return Err(QuoteError(format!(
                "Quantity for {} must be a number between 0 and 1,000,000.",
                mat.name
            )));
        }
        if line.qty == 0.0 {
            continue;
        }
        match needs.iter_mut().find(|n| n.mat.id == mat.id) {
            Some(existing) => existing.qty += line.qty,
            None => needs.push(Need { mat, qty: line.qty }),
        }
    }
    if needs.len() > MAX_ITEMS {
        return Err(QuoteError(format!("A quotation can include up to {MAX_ITEMS} materials.")));
    }
    Ok(needs)
}

fn delivery_fulfilment(c: &Cand, weight_kg: f64, subtotal: i64) -> Fulfilment {
    let policy = &c.ns.store.delivery;
    let km = c.ns.road_km;
    let (truck, trips, cost) = plan_truck(weight_kg, km);
    let free = policy.free_min.is_some_and(|m| subtotal >= m)
        && km <= policy.free_within_km
        && weight_kg <= policy.free_max_kg;
    let fee = if free { 0 } else { (cost * (1.0 + policy.surcharge)).round() as i64 };
    let haul = format!("{} by {}", trips_phrase(trips), truck.name);
    let note = if free {
        format!(
            "Free delivery on orders from {} within {:.0} km, up to {} kg. {}.",
            peso(policy.free_min.unwrap_or(0)),
            policy.free_within_km,
            policy.free_max_kg as i64,
            haul
        )
    } else if policy.surcharge > 0.0 {
        format!("{haul}, includes a {:.0}% store surcharge.", policy.surcharge * 100.0)
    } else {
        format!("{haul}.")
    };
    Fulfilment {
        method: "delivery",
        vehicle: truck.name.to_string(),
        trips,
        fee,
        free_delivery: free,
        note,
    }
}

fn pickup_fulfilment(c: &Cand, weight_kg: f64, a: &Assumptions) -> Fulfilment {
    let trips = ((weight_kg / a.own_capacity_kg).ceil() as u32).max(1);
    let round_trip = 2.0 * c.ns.road_km;
    let fee = (trips as f64 * round_trip * a.own_cost_per_km).round() as i64;
    Fulfilment {
        method: "pickup",
        vehicle: "your vehicle".to_string(),
        trips,
        fee,
        free_delivery: false,
        note: format!(
            "{} in your vehicle, about {:.0} km round trip each.",
            trips_phrase(trips),
            round_trip
        ),
    }
}

fn fulfil(
    c: &Cand,
    weight_kg: f64,
    subtotal: i64,
    a: &Assumptions,
    mode: DeliveryMode,
) -> Option<Fulfilment> {
    let delivery = c.can_deliver.then(|| delivery_fulfilment(c, weight_kg, subtotal));
    let pickup = pickup_fulfilment(c, weight_kg, a);
    match mode {
        DeliveryMode::Deliver => delivery,
        DeliveryMode::Pickup => Some(pickup),
        // Picking up is only sensible for a few trips; beyond that, prefer delivery.
        DeliveryMode::Either => match delivery {
            Some(d) if pickup.trips > MAX_PICKUP_TRIPS || d.fee <= pickup.fee => Some(d),
            _ => Some(pickup),
        },
    }
}

fn build_stops(
    subset: &[&Cand],
    assign: &[usize],
    needs: &[Need],
    a: &Assumptions,
    mode: DeliveryMode,
) -> Option<Vec<StopQuote>> {
    let mut stops = Vec::new();
    for (s, c) in subset.iter().enumerate() {
        let mut lines = Vec::new();
        let mut materials = 0i64;
        let mut weight = 0.0;
        for (i, need) in needs.iter().enumerate() {
            if assign[i] != s {
                continue;
            }
            let unit_price = c.prices[i]?;
            let line_total = (need.qty * unit_price as f64).round() as i64;
            materials += line_total;
            weight += need.qty * need.mat.weight_kg;
            lines.push(LineQuote {
                item_id: need.mat.id,
                name: need.mat.name,
                spec: need.mat.spec,
                unit: need.mat.unit,
                qty: need.qty,
                unit_price,
                line_total,
            });
        }
        if lines.is_empty() {
            continue;
        }
        let fulfilment = fulfil(c, weight, materials, a, mode)?;
        let total = materials + fulfilment.fee;
        stops.push(StopQuote {
            store_id: c.ns.store.id.clone(),
            store_name: c.ns.store.name.clone(),
            store_kind: c.ns.store.kind_label,
            lat: c.ns.store.lat,
            lng: c.ns.store.lng,
            road_km: c.ns.road_km,
            lines,
            materials,
            weight_kg: (weight * 10.0).round() / 10.0,
            fulfilment,
            total,
        });
    }
    stops.sort_by(|x, y| {
        x.road_km
            .partial_cmp(&y.road_km)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| x.store_id.cmp(&y.store_id))
    });
    Some(stops)
}

fn make_option(stops: Vec<StopQuote>, a: &Assumptions) -> QuoteOption {
    let materials_total: i64 = stops.iter().map(|s| s.materials).sum();
    let delivery_total: i64 = stops.iter().map(|s| s.fulfilment.fee).sum();
    let road_km_total: f64 = stops.iter().map(|s| s.road_km).sum();
    let used = stops.len();
    let landed_total = materials_total + delivery_total;
    let score = landed_total as f64
        + a.rank_per_km * road_km_total
        + a.rank_per_extra_stop * used.saturating_sub(1) as f64;
    let mut ids: Vec<&str> = stops.iter().map(|s| s.store_id.as_str()).collect();
    ids.sort_unstable();
    QuoteOption {
        id: ids.join("+"),
        rank: 0,
        kind: if used == 1 { "single" } else { "split" },
        stops,
        materials_total,
        delivery_total,
        landed_total,
        road_km_total: (road_km_total * 10.0).round() / 10.0,
        score,
    }
}

fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    fn go(start: usize, n: usize, k: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        for i in start..n {
            cur.push(i);
            go(i + 1, n, k, cur, out);
            cur.pop();
        }
    }
    let mut out = Vec::new();
    go(0, n, k, &mut Vec::new(), &mut out);
    out
}

/// Move single items between the stores of a subset while that lowers the score.
fn refine(
    mut assign: Vec<usize>,
    subset_len: usize,
    prices: &dyn Fn(usize, usize) -> Option<i64>,
    score: &dyn Fn(&[usize]) -> Option<f64>,
) -> Vec<usize> {
    let mut best = score(&assign).unwrap_or(f64::INFINITY);
    for _ in 0..30 {
        let mut improved = false;
        for i in 0..assign.len() {
            for s in 0..subset_len {
                if s == assign[i] || prices(s, i).is_none() {
                    continue;
                }
                let mut trial = assign.clone();
                trial[i] = s;
                if let Some(sc) = score(&trial).filter(|sc| sc + 0.5 < best) {
                    best = sc;
                    assign = trial;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
    assign
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

pub fn solve(req: &QuoteRequest) -> Result<QuoteResponse, QuoteError> {
    if !req.site.is_valid() {
        return Err(QuoteError("The site location is not valid.".into()));
    }
    let radius = if req.radius_km.is_finite() { req.radius_km.clamp(1.0, 40.0) } else { 10.0 };
    let a = Assumptions::resolve(&req.assumptions, req.priority);
    let all_needs = resolve_needs(&req.items)?;
    let max_stops = if req.allow_split { req.max_stops.unwrap_or(3).clamp(1, 4) } else { 1 };

    let (near, stores_in_radius) = world::stores_near(req.site, radius, a.road_factor, MAX_CANDIDATES);
    let mut notes = Vec::new();
    let mut excluded = Vec::new();

    // Candidate stores for the chosen delivery mode.
    let mut raw: Vec<(&NearStore, bool)> = Vec::new();
    for ns in &near {
        let p = &ns.store.delivery;
        let can_deliver = p.delivers && ns.road_km <= p.max_km;
        if req.delivery == DeliveryMode::Deliver && !can_deliver {
            let reason = if !p.delivers {
                "Pick-up only.".to_string()
            } else {
                format!("Delivers up to {:.0} km; your site is about {:.1} km away.", p.max_km, ns.road_km)
            };
            excluded.push(ExcludedStore {
                store_id: ns.store.id.clone(),
                name: ns.store.name.clone(),
                reason,
            });
            continue;
        }
        raw.push((ns, can_deliver));
    }

    // Items that no candidate lists can't be quoted.
    let mut unavailable = Vec::new();
    let mut needs: Vec<Need> = Vec::new();
    for n in all_needs {
        if raw.iter().any(|(ns, _)| ns.store.prices.contains_key(n.mat.id)) {
            needs.push(n);
        } else {
            unavailable.push(UnavailableItem { id: n.mat.id, name: n.mat.name, spec: n.mat.spec });
        }
    }

    let cands: Vec<Cand> = raw
        .iter()
        .map(|(ns, can_deliver)| Cand {
            ns,
            prices: needs.iter().map(|n| ns.store.prices.get(n.mat.id).copied()).collect(),
            can_deliver: *can_deliver,
        })
        .filter(|c| c.prices.iter().any(|p| p.is_some()))
        .collect();

    if near.is_empty() {
        notes.push(format!(
            "No sample stores within {radius:.0} km. Widen the search area or move the pin."
        ));
    } else if stores_in_radius > near.len() {
        notes.push(format!(
            "Compared the {} nearest of {} sample stores within {:.0} km.",
            near.len(),
            stores_in_radius,
            radius
        ));
    }
    if req.delivery == DeliveryMode::Deliver && cands.is_empty() && !near.is_empty() {
        notes.push("None of the nearby stores deliver this far. Try 'Either' or pick-up.".into());
    }

    let mut options: BTreeMap<String, QuoteOption> = BTreeMap::new();
    let mut keep = |opt: QuoteOption| {
        let better = options.get(&opt.id).is_none_or(|old| opt.score < old.score);
        if better {
            options.insert(opt.id.clone(), opt);
        }
    };

    if !needs.is_empty() && !cands.is_empty() {
        // Single-store options: one store lists everything.
        for c in &cands {
            if c.prices.iter().all(|p| p.is_some()) {
                let assign = vec![0usize; needs.len()];
                if let Some(stops) = build_stops(&[c], &assign, &needs, &a, req.delivery) {
                    keep(make_option(stops, &a));
                }
            }
        }

        // Split options: every subset of 2..=max_stops stores that covers all items.
        let useful: Vec<usize> = (0..cands.len()).collect();
        for k in 2..=max_stops.min(useful.len()) {
            for combo in combinations(useful.len(), k) {
                let subset: Vec<&Cand> = combo.iter().map(|&i| &cands[i]).collect();
                let covers = (0..needs.len()).all(|i| subset.iter().any(|c| c.prices[i].is_some()));
                if !covers {
                    continue;
                }
                // Start from the cheapest listing for each item.
                let start: Vec<usize> = (0..needs.len())
                    .map(|i| {
                        (0..subset.len())
                            .filter_map(|s| subset[s].prices[i].map(|p| (p, s)))
                            .min()
                            .map(|(_, s)| s)
                            .unwrap_or(0)
                    })
                    .collect();
                let price_at = |s: usize, i: usize| subset[s].prices[i];
                let score_of = |assign: &[usize]| -> Option<f64> {
                    build_stops(&subset, assign, &needs, &a, req.delivery)
                        .map(|st| make_option(st, &a).score)
                };
                let assign = refine(start, subset.len(), &price_at, &score_of);
                if let Some(stops) = build_stops(&subset, &assign, &needs, &a, req.delivery) {
                    // A subset where a store ends up unused is covered by a smaller subset.
                    if stops.len() == subset.len() {
                        keep(make_option(stops, &a));
                    }
                }
            }
        }
    }

    let mut ranked: Vec<QuoteOption> = options.into_values().collect();
    ranked.sort_by(|x, y| {
        x.score
            .partial_cmp(&y.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| x.landed_total.cmp(&y.landed_total))
            .then_with(|| x.id.cmp(&y.id))
    });
    // Always keep the best single-store option in view for comparison.
    let best_single = ranked.iter().position(|o| o.kind == "single");
    let mut shown: Vec<QuoteOption> = ranked.iter().take(MAX_OPTIONS).cloned().collect();
    if let Some(pos) = best_single.filter(|&pos| pos >= MAX_OPTIONS && !shown.is_empty()) {
        shown.pop();
        shown.push(ranked[pos].clone());
    }
    for (i, o) in shown.iter_mut().enumerate() {
        o.rank = i + 1;
    }

    let cheapest_listed_total = if needs.is_empty() || cands.is_empty() {
        None
    } else {
        Some(
            needs
                .iter()
                .enumerate()
                .filter_map(|(i, n)| {
                    cands
                        .iter()
                        .filter_map(|c| c.prices[i])
                        .min()
                        .map(|p| (n.qty * p as f64).round() as i64)
                })
                .sum(),
        )
    };

    Ok(QuoteResponse {
        compared_stores: cands.len(),
        stores_in_radius,
        options: shown,
        unavailable,
        excluded,
        cheapest_listed_total,
        assumptions: a,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{DeliveryPolicy, Store, StoreKind};

    fn sample_items() -> Vec<LineInput> {
        catalog::MATERIALS
            .iter()
            .filter(|m| m.sample_qty > 0.0)
            .map(|m| LineInput { id: m.id.to_string(), qty: m.sample_qty })
            .collect()
    }

    fn request(priority: Priority, delivery: DeliveryMode, split: bool) -> QuoteRequest {
        QuoteRequest {
            site: LatLng::new(14.5995, 120.9842),
            radius_km: 10.0,
            items: sample_items(),
            priority,
            delivery,
            allow_split: split,
            max_stops: Some(3),
            assumptions: AssumptionsInput::default(),
        }
    }

    fn synthetic_cand(ns: &NearStore) -> Cand<'_> {
        Cand { ns, prices: vec![Some(100)], can_deliver: true }
    }

    fn synthetic_store(road_km: f64, free_min: Option<i64>, surcharge: f64) -> NearStore {
        NearStore {
            store: Store {
                id: "test".into(),
                name: "Test Hardware".into(),
                kind: StoreKind::General,
                kind_label: StoreKind::General.label(),
                lat: 0.0,
                lng: 0.0,
                prices: BTreeMap::new(),
                delivery: DeliveryPolicy {
                    delivers: true,
                    max_km: 30.0,
                    surcharge,
                    free_min,
                    free_within_km: 8.0,
                    free_max_kg: 5_000.0,
                },
            },
            straight_km: road_km / 1.35,
            road_km,
        }
    }

    #[test]
    fn totals_add_up_everywhere() {
        let r = solve(&request(Priority::Cost, DeliveryMode::Either, true)).unwrap();
        assert!(!r.options.is_empty(), "expected at least one option");
        for o in &r.options {
            let mut landed = 0;
            for s in &o.stops {
                let lines: i64 = s.lines.iter().map(|l| l.line_total).sum();
                assert_eq!(lines, s.materials);
                assert_eq!(s.materials + s.fulfilment.fee, s.total);
                for l in &s.lines {
                    assert_eq!((l.qty * l.unit_price as f64).round() as i64, l.line_total);
                }
                landed += s.total;
            }
            assert_eq!(landed, o.landed_total);
            assert_eq!(o.materials_total + o.delivery_total, o.landed_total);
        }
    }

    #[test]
    fn every_quoted_item_is_bought_exactly_once() {
        let r = solve(&request(Priority::Balanced, DeliveryMode::Either, true)).unwrap();
        let unavailable: Vec<&str> = r.unavailable.iter().map(|u| u.id).collect();
        for o in &r.options {
            for item in sample_items() {
                if unavailable.contains(&item.id.as_str()) {
                    continue;
                }
                let bought: f64 = o
                    .stops
                    .iter()
                    .flat_map(|s| &s.lines)
                    .filter(|l| l.item_id == item.id)
                    .map(|l| l.qty)
                    .sum();
                assert!((bought - item.qty).abs() < 1e-9, "{} bought {bought}", item.id);
            }
        }
    }

    #[test]
    fn options_are_ranked_by_score() {
        let r = solve(&request(Priority::Balanced, DeliveryMode::Either, true)).unwrap();
        for w in r.options.windows(2) {
            // The best single store may be appended out of order; all others are sorted.
            if w[1].rank < MAX_OPTIONS || w[1].kind != "single" {
                assert!(w[0].score <= w[1].score + 1e-9);
            }
        }
        assert_eq!(r.options[0].rank, 1);
    }

    #[test]
    fn splitting_is_never_worse_when_optimising_cost() {
        let single = solve(&request(Priority::Cost, DeliveryMode::Either, false)).unwrap();
        let split = solve(&request(Priority::Cost, DeliveryMode::Either, true)).unwrap();
        if let (Some(a), Some(b)) = (single.options.first(), split.options.first()) {
            assert!(b.landed_total <= a.landed_total, "{} > {}", b.landed_total, a.landed_total);
        }
        assert!(single.options.iter().all(|o| o.kind == "single"));
    }

    #[test]
    fn delivery_only_mode_uses_delivering_stores_only() {
        let r = solve(&request(Priority::Cost, DeliveryMode::Deliver, true)).unwrap();
        for o in &r.options {
            for s in &o.stops {
                assert_eq!(s.fulfilment.method, "delivery");
            }
        }
    }

    #[test]
    fn pickup_mode_never_charges_a_delivery_fee() {
        let r = solve(&request(Priority::Cost, DeliveryMode::Pickup, true)).unwrap();
        for o in &r.options {
            for s in &o.stops {
                assert_eq!(s.fulfilment.method, "pickup");
                assert!(!s.fulfilment.free_delivery);
            }
        }
    }

    #[test]
    fn nearest_priority_prefers_the_shorter_trip() {
        let near = solve(&request(Priority::Nearest, DeliveryMode::Either, false)).unwrap();
        let cheap = solve(&request(Priority::Cost, DeliveryMode::Either, false)).unwrap();
        if let (Some(n), Some(c)) = (near.options.first(), cheap.options.first()) {
            assert!(n.road_km_total <= c.road_km_total + 1e-9);
        }
    }

    #[test]
    fn truck_planner_picks_the_cheapest_fleet() {
        // Light load: the multicab wins.
        let (t, trips, cost) = plan_truck(100.0, 10.0);
        assert_eq!((t.name, trips), ("multicab", 1));
        assert!((cost - 680.0).abs() < 1e-9);
        // 9 t over 10 km: three small-truck trips (4,440) beat one 10-wheeler (5,950).
        let (t, trips, cost) = plan_truck(9_000.0, 10.0);
        assert_eq!((t.name, trips), ("small truck", 3));
        assert!((cost - 4_440.0).abs() < 1e-9);
        // 14 t over 10 km: one 10-wheeler (5,950) beats 2 x 6-wheeler (6,960) and 5 x small truck (7,400).
        let (t, trips, cost) = plan_truck(14_000.0, 10.0);
        assert_eq!((t.name, trips), ("10-wheeler", 1));
        assert!((cost - 5_950.0).abs() < 1e-9);
        // Very heavy loads need several trips.
        let (_, trips, _) = plan_truck(40_000.0, 5.0);
        assert!(trips >= 3);
        // The planner always matches a brute-force minimum.
        for w in [50.0, 790.0, 801.0, 2_999.0, 7_900.0, 12_345.0, 31_000.0] {
            for km in [0.5, 4.0, 12.0, 30.0] {
                let brute = TRUCKS
                    .iter()
                    .map(|t| ((w / t.capacity_kg).ceil().max(1.0)) * (t.base + t.per_km * km))
                    .fold(f64::INFINITY, f64::min);
                assert!((plan_truck(w, km).2 - brute).abs() < 1e-6, "w={w} km={km}");
            }
        }
    }

    #[test]
    fn free_delivery_applies_at_the_threshold_and_inside_the_radius() {
        let ns = synthetic_store(6.0, Some(20_000), 0.0);
        let c = synthetic_cand(&ns);
        assert!(delivery_fulfilment(&c, 500.0, 20_000).free_delivery);
        assert_eq!(delivery_fulfilment(&c, 500.0, 20_000).fee, 0);
        assert!(!delivery_fulfilment(&c, 500.0, 19_999).free_delivery);
        // Outside the free-delivery radius the fee applies even above the threshold.
        let far = synthetic_store(9.0, Some(20_000), 0.0);
        assert!(!delivery_fulfilment(&synthetic_cand(&far), 500.0, 50_000).free_delivery);
        // Heavy loads (here 9 t against a 5 t cap) are never free.
        assert!(!delivery_fulfilment(&c, 9_000.0, 50_000).free_delivery);
        assert!(delivery_fulfilment(&c, 9_000.0, 50_000).fee > 0);
    }

    #[test]
    fn surcharge_raises_the_fee() {
        let plain = synthetic_store(10.0, None, 0.0);
        let pricey = synthetic_store(10.0, None, 0.10);
        let a = delivery_fulfilment(&synthetic_cand(&plain), 100.0, 1_000).fee;
        let b = delivery_fulfilment(&synthetic_cand(&pricey), 100.0, 1_000).fee;
        assert_eq!(a, 680);
        assert_eq!(b, 748);
    }

    #[test]
    fn pickup_cost_scales_with_trips_and_distance() {
        let ns = synthetic_store(10.0, None, 0.0);
        let c = synthetic_cand(&ns);
        let a = Assumptions::resolve(&AssumptionsInput::default(), Priority::Cost);
        // 1,000 kg fits in one 1,500 kg trip: 2 x 10 km x 15 = 300.
        assert_eq!(pickup_fulfilment(&c, 1_000.0, &a).fee, 300);
        // 3,100 kg needs 3 trips.
        let p = pickup_fulfilment(&c, 3_100.0, &a);
        assert_eq!((p.trips, p.fee), (3, 900));
    }

    #[test]
    fn either_mode_delivers_loads_too_big_to_collect() {
        let ns = synthetic_store(10.0, None, 0.0);
        let c = synthetic_cand(&ns);
        let a = Assumptions::resolve(&AssumptionsInput::default(), Priority::Cost);
        // 24 t would take 16 trips in a 1.5 t vehicle: deliver, even if that costs more.
        let f = fulfil(&c, 24_000.0, 100_000, &a, DeliveryMode::Either).unwrap();
        assert_eq!(f.method, "delivery");
        // A light load is cheaper to collect.
        let f = fulfil(&c, 300.0, 5_000, &a, DeliveryMode::Either).unwrap();
        assert_eq!(f.method, "pickup");
    }

    #[test]
    fn empty_lists_and_bad_input_are_handled() {
        let mut req = request(Priority::Cost, DeliveryMode::Either, true);
        req.items.clear();
        let r = solve(&req).unwrap();
        assert!(r.options.is_empty() && r.cheapest_listed_total.is_none());

        let mut bad = request(Priority::Cost, DeliveryMode::Either, true);
        bad.items = vec![LineInput { id: "unobtainium".into(), qty: 1.0 }];
        assert!(solve(&bad).is_err());

        let mut neg = request(Priority::Cost, DeliveryMode::Either, true);
        neg.items = vec![LineInput { id: "cement".into(), qty: -3.0 }];
        assert!(solve(&neg).is_err());

        let mut nowhere = request(Priority::Cost, DeliveryMode::Either, true);
        nowhere.site = LatLng::new(f64::NAN, 0.0);
        assert!(solve(&nowhere).is_err());
    }

    #[test]
    fn duplicate_lines_are_merged_and_zero_quantities_skipped() {
        let mut req = request(Priority::Cost, DeliveryMode::Either, false);
        req.items = vec![
            LineInput { id: "cement".into(), qty: 10.0 },
            LineInput { id: "cement".into(), qty: 5.0 },
            LineInput { id: "nails".into(), qty: 0.0 },
        ];
        let r = solve(&req).unwrap();
        if let Some(o) = r.options.first() {
            let qty: f64 = o.stops.iter().flat_map(|s| &s.lines).map(|l| l.qty).sum();
            assert_eq!(qty, 15.0);
            assert!(o.stops.iter().flat_map(|s| &s.lines).all(|l| l.item_id == "cement"));
        }
    }

    #[test]
    fn peso_formatting() {
        assert_eq!(peso(0), "₱0");
        assert_eq!(peso(999), "₱999");
        assert_eq!(peso(1_000), "₱1,000");
        assert_eq!(peso(1_234_567), "₱1,234,567");
        assert_eq!(peso(-2_500), "-₱2,500");
    }
}
