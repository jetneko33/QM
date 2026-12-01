//! Small geographic helpers: points, bounding boxes and great-circle distance.

use serde::{Deserialize, Serialize};

pub const EARTH_RADIUS_KM: f64 = 6371.0088;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LatLng {
    pub lat: f64,
    pub lng: f64,
}

impl LatLng {
    pub fn new(lat: f64, lng: f64) -> Self {
        Self { lat, lng }
    }

    pub fn is_valid(&self) -> bool {
        self.lat.is_finite()
            && self.lng.is_finite()
            && self.lat.abs() <= 90.0
            && self.lng.abs() <= 180.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BBox {
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
}

impl BBox {
    /// Box that fully contains a circle of `radius_km` around `center`.
    pub fn around(center: LatLng, radius_km: f64) -> Self {
        let dlat = (radius_km / EARTH_RADIUS_KM).to_degrees();
        let dlng = dlat / center.lat.to_radians().cos().abs().max(0.05);
        Self {
            south: center.lat - dlat,
            north: center.lat + dlat,
            west: center.lng - dlng,
            east: center.lng + dlng,
        }
    }

    pub fn contains(&self, p: LatLng) -> bool {
        p.lat >= self.south && p.lat <= self.north && p.lng >= self.west && p.lng <= self.east
    }

    pub fn is_valid(&self) -> bool {
        [self.south, self.west, self.north, self.east]
            .iter()
            .all(|v| v.is_finite())
            && self.south < self.north
            && self.west < self.east
            && self.south >= -90.0
            && self.north <= 90.0
            && self.west >= -180.0
            && self.east <= 180.0
    }
}

/// Great-circle distance in kilometres.
pub fn haversine_km(a: LatLng, b: LatLng) -> f64 {
    let (phi1, phi2) = (a.lat.to_radians(), b.lat.to_radians());
    let dphi = phi2 - phi1;
    let dlambda = (b.lng - a.lng).to_radians();
    let h = (dphi / 2.0).sin().powi(2) + phi1.cos() * phi2.cos() * (dlambda / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * h.sqrt().min(1.0).asin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_degree_of_longitude_at_the_equator() {
        let d = haversine_km(LatLng::new(0.0, 0.0), LatLng::new(0.0, 1.0));
        assert!((d - 111.195).abs() < 0.01, "got {d}");
    }

    #[test]
    fn distance_is_symmetric_and_zero_for_same_point() {
        let a = LatLng::new(14.5995, 120.9842);
        let b = LatLng::new(14.2722, 121.1244);
        assert_eq!(haversine_km(a, a), 0.0);
        assert!((haversine_km(a, b) - haversine_km(b, a)).abs() < 1e-9);
        assert!(haversine_km(a, b) > 30.0 && haversine_km(a, b) < 50.0);
    }

    #[test]
    fn bbox_around_contains_the_circle() {
        let c = LatLng::new(14.4, 121.0);
        let b = BBox::around(c, 10.0);
        // A point 9.9 km due north and one 9.9 km due east are inside.
        let north = LatLng::new(c.lat + (9.9 / EARTH_RADIUS_KM).to_degrees(), c.lng);
        let east = LatLng::new(
            c.lat,
            c.lng + (9.9 / EARTH_RADIUS_KM).to_degrees() / c.lat.to_radians().cos(),
        );
        assert!(b.contains(north) && b.contains(east));
        assert!(b.is_valid());
    }
}
