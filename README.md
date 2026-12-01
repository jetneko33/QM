# QuoteMap

Pin your site on a map, see the hardware stores around it, and get an automatic landed-cost quotation
(materials plus getting them to site) across the nearest stores, including orders split between stores.

**This is a prototype.** Stores, prices and delivery terms are generated placeholders, not real suppliers.

## Run it

```bash
cargo run --release          # http://127.0.0.1:8787
QUOTEMAP_ADDR=0.0.0.0:3000 cargo run --release     # another address
cargo test                   # 25 tests
```

Needs Rust 1.85 or newer (edition 2024). The release binary is about 3 MB and contains the whole front-end,
fonts and Leaflet, so it can be copied to a server and run alone. The only outside request the app makes is
for map tiles (OpenStreetMap).

## What you can do

1. **Pin your site.** Click the map, drag the pin, type coordinates, use your location, or start from a sample city.
2. **See nearby stores.** The 12 nearest sample stores get lettered tags and a listing with prices and
   delivery terms. "All stores" browses every placeholder store in view; "Range rings" shows the search radius.
3. **Set your materials.** Eleven materials, each with a switch and a quantity. A sample list is loaded.
4. **Choose how to compare.** *Canvassing (Pro)* compares up to five options and can split the order across up
   to three stores. Ranking: lowest cost, balanced, or nearest. Delivery: delivered, pick-up, or either.
5. **Read the quotation.** The best option's landed total, savings against the best single-store option, every
   option as a tab, each store's lines, delivery and pick-up costs, how it was calculated, and a copy button.

With Canvassing switched off you get the free view: the nearest single store that has everything.

## How the numbers work

- **Stores.** The map is split into small grid cells; each cell's stores come from a seeded random generator
  keyed to the cell, so the same place always has the same stores, at any zoom or pin position.
- **Distance.** Straight-line distance times a road factor (default 1.35). It is not a routed distance.
- **Delivery.** Each store has its own range, optional surcharge and optional free-delivery rule (minimum order,
  distance and weight limit). Otherwise the cheapest mix of trucks from a sample rate table is used.
- **Pick-up.** Round trips in your own vehicle at your cost per kilometre and load per trip. In "Either" mode,
  loads needing more than 3 trips are delivered instead.
- **Split orders.** Every combination of up to three stores that covers the list is searched. Each item
  starts at its cheapest listing, then items move between stores while that lowers the score, because hauling
  fees and free-delivery thresholds depend on what ends up where.
- **Ranking.** Lowest cost ranks by landed total. Balanced adds ₱6 per km and ₱300 per extra store.
  Nearest ranks by total road distance first.

## API

| Method and path | Purpose |
| --- | --- |
| `GET /api/health` | liveness |
| `GET /api/catalog` | materials, units, weights, base prices |
| `GET /api/stores?south&west&north&east` | stores in a map area (zoom in; large areas are refused) |
| `GET /api/stores/near?lat&lng&radius_km&limit&road_factor` | nearest stores with full listings |
| `POST /api/quote` | landed-cost options for a site and a list |

## Layout

```
src/geo.rs        points, bounding boxes, great-circle distance
src/catalog.rs    the materials
src/world.rs      deterministic placeholder store generator
src/quote.rs      landed cost, truck planning, single and split options
src/main.rs       axum server, JSON API, embedded static files
static/           index.html, css/, js/, fonts/, vendor/leaflet
DESIGN.md         the design direction and the motion inventory
COPY_AUDIT.md     a persuasion and honesty audit of the on-screen copy
```

## Before this goes near real users

- Replace `src/world.rs` with real listings. The rest of the app only needs `Store` values with prices and a
  delivery policy.
- Map tiles come from the public OpenStreetMap server, which is for light use. For production use a tile
  provider and read its terms.
- Road distance and truck rates are estimates. A routing service would replace the road factor.
- Nothing is stored on a server. The pin, list and settings are remembered in the browser only.
- There is no sign-in and no payment. "Canvassing Pro" is a switch, not a paywall.
