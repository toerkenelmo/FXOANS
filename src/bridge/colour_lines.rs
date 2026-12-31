//! The blue and orange taxi lines some aprons have beside the yellow one (Munich's W1 and
//! D3, Frankfurt's N), from OpenStreetMap.
//!
//! The airport build keeps no line colours: the scenery data most lines come from has one
//! kind of centreline. OpenStreetMap does say, by a `colour` tag or in the taxiway's name
//! ("N ORANGE"), so those ways are asked for on their own when an airport is first shown
//! and kept beside it.

use crate::sources::{http::Http, osm::overpass::DEFAULT_MIRRORS};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

const FILE: &str = "colour-lines.json";
/// Asked for again after this long: aprons are repainted, though not often.
const KEEP: Duration = Duration::from_secs(90 * 86_400);

/// A line's colour, and its taxiway's name without the colour in it.
fn read_tags(tags: &Value) -> Option<(&'static str, String)> {
    let tag = |k: &str| tags.get(k).and_then(Value::as_str).unwrap_or("").trim().to_uppercase();
    let named = [tag("ref"), tag("name")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
    let says = |s: &str| if s.contains("ORANGE") { Some("orange") } else if s.contains("BLUE") { Some("blue") } else { None };
    let colour = says(&tag("colour")).or_else(|| says(&tag("color"))).or_else(|| says(&named))?;
    let name = named.replace("ORANGE", "").replace("BLUE", "");
    Some((colour, name.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_string()))
}

/// Overpass's answer (`out tags geom`) as a GeoJSON collection of the coloured lines.
fn to_geojson(text: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(text)?;
    let ways = v.get("elements").and_then(Value::as_array).ok_or_else(|| anyhow!("no elements"))?;
    let features: Vec<Value> = ways
        .iter()
        .filter_map(|w| {
            let (colour, name) = read_tags(w.get("tags")?)?;
            let line: Vec<Value> = w.get("geometry")?.as_array()?.iter().filter_map(|p| Some(json!([p.get("lon")?.as_f64()?, p.get("lat")?.as_f64()?]))).collect();
            (line.len() > 1).then(|| json!({"type":"Feature","geometry":{"type":"LineString","coordinates":line},"properties":{"idlin":name,"colour":colour}}))
        })
        .collect();
    Ok(json!({"type":"FeatureCollection","features":features}))
}

/// The coloured lines within `bbox` (west, south, east, north), from `dir` or the network.
pub fn of(dir: &Path, icao: &str, bbox: [f64; 4]) -> Result<Value> {
    let file = dir.join(FILE);
    let kept = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < KEEP);
    if let (Some(v), true) = (&kept, fresh) {
        return Ok(v.clone());
    }
    let [w, s, e, n] = bbox;
    let bb = format!("({s:.5},{w:.5},{n:.5},{e:.5})");
    let mut q = String::from("[out:json][timeout:25];(");
    for key in ["colour", "color", "ref", "name"] {
        q.push_str(&format!("way[\"aeroway\"~\"^(taxiway|taxilane)$\"][\"{key}\"~\"blue|orange\",i]{bb};"));
    }
    q.push_str(");out tags geom;");
    let mut last = anyhow!("no server asked");
    for url in DEFAULT_MIRRORS {
        match fetch(url, &q).and_then(|t| to_geojson(&t)) {
            Ok(v) => {
                // Only beside an airport that is kept: a folder of its own would read as one half built.
                if dir.join("manifest.json").is_file() {
                    let _ = std::fs::write(&file, v.to_string());
                }
                let count = v["features"].as_array().map_or(0, Vec::len);
                crate::term::info(&format!("[{icao}] Blue and orange taxi lines: {count}"));
                return Ok(v);
            }
            Err(e) => last = e,
        }
    }
    kept.ok_or(last)
}

fn fetch(url: &str, query: &str) -> Result<String> {
    // Short: the map is on the display already, and these come on top when they come.
    Http::new(30, 0).post_form_text_once(url, &[("data", query)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_off_the_tag_or_the_name() {
        let osm = r#"{"elements":[
          {"type":"way","tags":{"aeroway":"taxiway","colour":"orange","ref":"W1"},"geometry":[{"lat":48.1,"lon":11.1},{"lat":48.2,"lon":11.1}]},
          {"type":"way","tags":{"aeroway":"taxiway","ref":"N7 Blue"},"geometry":[{"lat":48.1,"lon":11.1},{"lat":48.2,"lon":11.1}]},
          {"type":"way","tags":{"aeroway":"taxiway","ref":"n/ ORANGE"},"geometry":[{"lat":48.1,"lon":11.1},{"lat":48.2,"lon":11.1}]},
          {"type":"way","tags":{"aeroway":"taxiway","colour":"yellow","ref":"S"},"geometry":[{"lat":48.1,"lon":11.1},{"lat":48.2,"lon":11.1}]},
          {"type":"way","tags":{"aeroway":"taxiway","colour":"blue"},"geometry":[{"lat":48.1,"lon":11.1}]}]}"#;
        let v = to_geojson(osm).unwrap();
        let got: Vec<(&str, &str)> = v["features"].as_array().unwrap().iter().map(|f| (f["properties"]["idlin"].as_str().unwrap(), f["properties"]["colour"].as_str().unwrap())).collect();
        assert_eq!(got, [("W1", "orange"), ("N7", "blue"), ("N", "orange")]);
        assert_eq!(v["features"][0]["geometry"]["coordinates"][0], serde_json::json!([11.1, 48.1]));
        assert!(to_geojson("<html>busy</html>").is_err());
    }
}
