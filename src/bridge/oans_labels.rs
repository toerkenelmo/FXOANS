//! Taxiway names for the iniBuilds OANS (A350 2.0.0, A380).
//!
//! That gauge names taxiways from `taxiwayelement` alone, at each element's `centroid`; it
//! never reads a name off a guidance line. The generator builds the pavement by merging what
//! abuts into as few polygons as it can, so most of it carries no name (Munich: 5 of 55
//! taxiways named), and the centre of a merged slab need not lie on the taxiway it is named
//! after. The guidance lines know every name and where it runs. So the pavement is served
//! without names, and beside it a one-metre square of the same pavement for each place a
//! name belongs, which paints nothing new and gives the gauge a name to write there.

use super::store::AirportData;
use crate::geom::ops;
use crate::model::{AmdbFeature, Layer};
use geo_types::{Coord, Geometry, LineString};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Between places tried along a line, metres.
const STEP: f64 = 10.0;
/// A long taxiway is named again this far on.
const REPEAT: f64 = 500.0;
/// Clear of other taxiways and runways, a name is clear enough at this distance.
const CLEAR: f64 = 60.0;
/// Names closer together than this start to run into each other.
const APART: f64 = 110.0;
/// Ids of the squares, past any the converter numbers taxiway elements with.
const FIRST_ID: i64 = 14_900_001;

fn lines(g: &Geometry<f64>) -> Vec<&LineString<f64>> {
    match g {
        Geometry::LineString(l) => vec![l],
        Geometry::MultiLineString(m) => m.0.iter().collect(),
        _ => vec![],
    }
}

/// Points along a line every [`STEP`], centred so that a short line gives its middle.
fn sample(l: &LineString<f64>) -> Vec<Coord<f64>> {
    let len = ops::length(l);
    let n = (len / STEP).floor() as usize;
    let first = (len - n as f64 * STEP) / 2.0;
    (0..=n).map(|i| ops::point_at(l, first + i as f64 * STEP)).collect()
}

fn cell(c: Coord<f64>) -> (i64, i64) {
    ((c.x / CLEAR).floor() as i64, (c.y / CLEAR).floor() as i64)
}

/// Where each taxiway's name goes: (name, place), from the guidance lines.
fn places(guidance: &[AmdbFeature], runways: &[AmdbFeature]) -> Vec<(String, Coord<f64>)> {
    let mut by_name: BTreeMap<&str, Vec<Coord<f64>>> = BTreeMap::new();
    for f in guidance {
        let Some(name) = f.get_str("idlin").filter(|n| !n.trim().is_empty()) else { continue };
        by_name.entry(name).or_default().extend(lines(&f.geom).into_iter().filter(|l| l.0.len() > 1).flat_map(sample));
    }
    by_name.retain(|_, pts| !pts.is_empty());

    let mut grid: HashMap<(i64, i64), Vec<(&str, Coord<f64>)>> = HashMap::new();
    for (name, pts) in &by_name {
        for p in pts {
            grid.entry(cell(*p)).or_default().push((name, *p));
        }
    }
    let edges: Vec<&LineString<f64>> = runways
        .iter()
        .flat_map(|f| match &f.geom {
            Geometry::Polygon(p) => vec![p],
            Geometry::MultiPolygon(m) => m.0.iter().collect(),
            _ => vec![],
        })
        .map(|p| p.exterior())
        .collect();
    let on_runway = |c: Coord<f64>| {
        runways.iter().any(|f| match &f.geom {
            Geometry::Polygon(p) => ops::poly_contains_point(p, c),
            Geometry::MultiPolygon(m) => ops::mp_contains_point(m, c),
            _ => false,
        })
    };
    // How far a place is from anything its name could be taken to belong to, up to CLEAR.
    let clearance = |name: &str, c: Coord<f64>| {
        if on_runway(c) {
            return -CLEAR;
        }
        let (cx, cy) = cell(c);
        let mut d = CLEAR;
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for (n, p) in grid.get(&(x, y)).into_iter().flatten() {
                    if *n != name {
                        d = d.min(ops::dist(c, *p));
                    }
                }
            }
        }
        edges.iter().fold(d, |d, e| d.min(ops::point_line_dist(c, e)))
    };

    // The shortest first: a connector has one place its name can go, a parallel taxiway many.
    let mut order: Vec<(&str, Vec<Coord<f64>>)> = by_name.into_iter().collect();
    order.sort_by_key(|(_, pts)| pts.len());
    let mut placed: Vec<(String, Coord<f64>)> = Vec::new();
    for (name, pts) in order {
        let n = pts.len() as f64;
        let middle = Coord { x: pts.iter().map(|p| p.x).sum::<f64>() / n, y: pts.iter().map(|p| p.y).sum::<f64>() / n };
        let reach = pts.iter().map(|p| ops::dist(*p, middle)).fold(1.0, f64::max);
        let tried: Vec<(Coord<f64>, f64)> = pts.iter().map(|p| (*p, clearance(name, *p))).collect();
        let mut own: Vec<Coord<f64>> = Vec::new();
        loop {
            let near = |c: Coord<f64>, to: &[Coord<f64>]| to.iter().map(|o| ops::dist(c, *o)).fold(f64::MAX, f64::min);
            let best = tried
                .iter()
                .filter(|(c, _)| own.is_empty() || near(*c, &own) >= REPEAT)
                .map(|(c, clear)| {
                    let apart = placed.iter().map(|(_, o)| ops::dist(*c, *o)).fold(APART, f64::min);
                    // Then the middle of the taxiway for its first name, and a steady
                    // distance from the last one for those after it.
                    let settle = if own.is_empty() { ops::dist(*c, middle) / reach } else { (near(*c, &own) - REPEAT) / REPEAT };
                    (*c, clear / CLEAR + apart / APART - 0.5 * settle.min(2.0), clear.min(apart))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1));
            let Some((c, _, room)) = best else { break };
            // Every taxiway is named once whatever the room; again only where it is legible.
            if !own.is_empty() && room < CLEAR / 2.0 {
                break;
            }
            own.push(c);
            placed.push((name.to_string(), c));
        }
    }
    placed
}

/// The airport's taxiway elements with every taxiway named where it runs.
pub fn taxiway_elements(ap: &AirportData) -> Vec<AmdbFeature> {
    let of = |l: Layer| ap.layers.get(&l).map(Vec::as_slice).unwrap_or(&[]);
    label(of(Layer::TaxiwayElement), of(Layer::TaxiwayGuidanceLine), of(Layer::RunwayElement))
}

fn label(pavement: &[AmdbFeature], guidance: &[AmdbFeature], runways: &[AmdbFeature]) -> Vec<AmdbFeature> {
    let mut out = pavement.to_vec();
    // Without pavement there is nothing for a square to match, nor a taxiway to name.
    let Some(like) = pavement.first() else { return out };
    let places = places(guidance, runways);
    let named: BTreeSet<&str> = places.iter().map(|(n, _)| n.as_str()).collect();
    for f in &mut out {
        // A name only the pavement knows stays with it.
        if f.get_str("idlin").is_some_and(|n| named.contains(n)) {
            f.props.insert("idlin".to_string(), Value::Null);
        }
    }
    for (i, (name, c)) in places.iter().enumerate() {
        let mut f = AmdbFeature::new(Layer::TaxiwayElement, ops::rect_centered(*c, 0.0, 1.0, 1.0));
        f.props = like.props.clone();
        f.props.insert("idlin".to_string(), Value::from(name.as_str()));
        f.props.insert("id".to_string(), Value::from(FIRST_ID + i as i64));
        out.push(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(name: &str, pts: &[(f64, f64)]) -> AmdbFeature {
        let mut f = AmdbFeature::new(Layer::TaxiwayGuidanceLine, LineString(pts.iter().map(|(x, y)| Coord { x: *x, y: *y }).collect()));
        f.props.insert("idlin".to_string(), Value::from(name));
        f
    }

    fn slab(name: Option<&str>) -> AmdbFeature {
        let mut f = AmdbFeature::new(Layer::TaxiwayElement, ops::rect_centered(Coord { x: 1000.0, y: 0.0 }, 90.0, 2000.0, 30.0));
        f.props.insert("idlin".to_string(), name.map(Value::from).unwrap_or(Value::Null));
        f
    }

    #[test]
    fn every_taxiway_is_named_on_its_own_line() {
        // A parallel taxiway in pieces, two links from it to a runway, a slab that knows one.
        let guidance = [
            line("N", &[(0.0, 0.0), (700.0, 0.0)]),
            line("N", &[(700.0, 0.0), (2000.0, 0.0)]),
            line("A1", &[(300.0, 0.0), (300.0, 200.0)]),
            line("A2", &[(1500.0, 0.0), (1500.0, 200.0)]),
            line("", &[(0.0, -300.0), (500.0, -300.0)]),
        ];
        let runway = AmdbFeature::new(Layer::RunwayElement, ops::rect_centered(Coord { x: 1000.0, y: 200.0 }, 90.0, 2400.0, 60.0));
        let out = label(&[slab(Some("N")), slab(Some("Z"))], &guidance, &[runway]);
        assert!(out[0].get_str("idlin").is_none(), "the slab's own name gives way");
        assert_eq!(out[1].get_str("idlin"), Some("Z"), "unless nothing else knows it");

        let at = |name: &str| -> Vec<Coord<f64>> {
            out[2..].iter().filter(|f| f.get_str("idlin") == Some(name)).filter_map(|f| if let Geometry::Polygon(p) = &f.geom { Some(ops::centroid(p)) } else { None }).collect()
        };
        for (name, x) in [("A1", 300.0), ("A2", 1500.0)] {
            let p = at(name);
            assert_eq!(p.len(), 1, "{name} once");
            assert!((p[0].x - x).abs() < 0.1 && p[0].y > 40.0 && p[0].y < 140.0, "{name} between the taxiway and the runway: {p:?}");
        }
        let n = at("N");
        assert!((2..=4).contains(&n.len()), "a long taxiway more than once: {n:?}");
        for (i, a) in n.iter().enumerate() {
            assert!(a.y.abs() < 0.1, "on its line");
            assert!((a.x - 300.0).abs() > 30.0 && (a.x - 1500.0).abs() > 30.0, "not at a junction: {a:?}");
            assert!(n[i + 1..].iter().all(|b| ops::dist(*a, *b) >= REPEAT));
        }
        let ids: BTreeSet<i64> = out[2..].iter().filter_map(|f| f.props.get("id")?.as_i64()).collect();
        assert_eq!(ids.len(), out.len() - 2, "ids of their own");
    }

    #[test]
    fn nothing_to_name_changes_nothing() {
        assert!(label(&[], &[line("A", &[(0.0, 0.0), (50.0, 0.0)])], &[]).is_empty());
        let out = label(&[slab(Some("B"))], &[], &[]);
        assert_eq!((out.len(), out[0].get_str("idlin")), (1, Some("B")));
    }
}
