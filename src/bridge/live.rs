//! What OpenStreetMap says about an airport's ground today: taxiways with their present
//! names, the blue and orange lines beside them, holding positions, stands, aprons and
//! terminals.
//!
//! The airports the bridge serves are built ahead of time, and take their taxi lines and
//! names from X-Plane's scenery, which can be years behind an airport that renames its
//! taxiways (Munich) or builds a terminal (Frankfurt). OpenStreetMap is corrected within
//! weeks, so the FX OANS displays lay this over the built airport, and fall back on the
//! built one where OpenStreetMap has little.

use crate::sources::{http::Http, osm::overpass::DEFAULT_MIRRORS};
use anyhow::{anyhow, Result};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

const FILE: &str = "osm-live.json";
/// Asked for again after this long. An older copy still does when no server answers.
const KEEP: Duration = Duration::from_secs(14 * 86_400);
/// Half the length of the bar drawn for a holding position that is a point, metres.
const HOLD_HALF_M: f64 = 14.0;

type Pt = (f64, f64); // lon, lat

fn tag(e: &Value, k: &str) -> String {
    e.get("tags").and_then(|t| t.get(k)).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

fn points(g: &Value) -> Vec<Pt> {
    g.as_array().into_iter().flatten().filter_map(|p| Some((p.get("lon")?.as_f64()?, p.get("lat")?.as_f64()?))).collect()
}

/// A line's colour if it has one, and its taxiway's name without the colour in it.
fn name_and_colour(e: &Value) -> (String, Option<&'static str>) {
    let named = [tag(e, "ref"), tag(e, "name")].into_iter().find(|s| !s.is_empty()).unwrap_or_default().to_uppercase();
    let says = |s: &str| if s.contains("ORANGE") { Some("orange") } else if s.contains("BLUE") { Some("blue") } else { None };
    let colour = says(&tag(e, "colour").to_uppercase()).or_else(|| says(&tag(e, "color").to_uppercase())).or_else(|| says(&named));
    // "CENTER" tells the yellow line from the two beside it, as the colours do.
    let name = ["ORANGE", "BLUE", "CENTER", "CENTRE"].iter().fold(named, |n, w| n.replace(w, ""));
    let name = name.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_string();
    // A sentence is a description, not a designator.
    (if name.chars().count() > 12 || !name.contains(|c: char| c.is_ascii_alphabetic()) { String::new() } else { name }, colour)
}

/// Join a relation's member ways into closed rings.
fn rings(e: &Value, role: &str) -> Vec<Vec<Pt>> {
    let mut parts: Vec<Vec<Pt>> = e
        .get("members")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|m| {
            let r = m.get("role").and_then(Value::as_str).unwrap_or("");
            r == role || (role == "outer" && r.is_empty())
        })
        .filter_map(|m| m.get("geometry").map(points))
        .filter(|p| p.len() > 1)
        .collect();
    let mut out = Vec::new();
    while let Some(mut ring) = parts.pop() {
        while ring.first() != ring.last() {
            let end = *ring.last().unwrap();
            let Some(i) = parts.iter().position(|p| p.first() == Some(&end) || p.last() == Some(&end)) else { break };
            let mut next = parts.swap_remove(i);
            if next.first() != Some(&end) {
                next.reverse();
            }
            ring.extend(next.into_iter().skip(1));
        }
        if ring.len() > 3 && ring.first() == ring.last() {
            out.push(ring);
        }
    }
    out
}

fn coords(p: &[Pt]) -> Value {
    Value::Array(p.iter().map(|(x, y)| json!([x, y])).collect())
}

/// Areas of an element as polygon geometries: a closed way, or a relation's rings.
fn areas(e: &Value) -> Vec<Value> {
    if e.get("type").and_then(Value::as_str) == Some("relation") {
        let inner: Vec<Value> = rings(e, "inner").iter().map(|r| coords(r)).collect();
        // The display fills even-odd, so holes need not be matched to the ring they are in.
        return rings(e, "outer").iter().enumerate().map(|(i, r)| json!({"type":"Polygon","coordinates":std::iter::once(coords(r)).chain(if i == 0 { inner.clone() } else { vec![] }).collect::<Vec<_>>()})).collect();
    }
    let p = e.get("geometry").map(points).unwrap_or_default();
    if p.len() > 3 && p.first() == p.last() { vec![json!({"type":"Polygon","coordinates":[coords(&p)]})] } else { vec![] }
}

/// Overpass's answer (`out body geom`) as layers named and shaped like the built airport's.
fn to_layers(text: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(text)?;
    let all = v.get("elements").and_then(Value::as_array).ok_or_else(|| anyhow!("no elements"))?;
    // Overpass reports running out of time inside an answer that is otherwise well formed.
    if let Some(r) = v.get("remark").and_then(Value::as_str).filter(|r| r.contains("error")) {
        return Err(anyhow!("{r}"));
    }
    let kind = |e: &Value| tag(e, "aeroway");
    let is_way = |e: &Value| e.get("type").and_then(Value::as_str) == Some("way");
    let ids = |e: &Value| -> Vec<i64> { e.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect() };

    // Which way a taxiway runs at each of its nodes, for the bars across it.
    let mut heading: HashMap<i64, (Pt, Pt)> = HashMap::new();
    let mut on_taxiway: HashSet<i64> = HashSet::new();
    for e in all.iter().filter(|e| is_way(e) && matches!(kind(e).as_str(), "taxiway" | "taxilane")) {
        let (n, p) = (ids(e), e.get("geometry").map(points).unwrap_or_default());
        on_taxiway.extend(&n);
        if n.len() == p.len() && p.len() > 1 {
            for i in 0..p.len() {
                heading.entry(n[i]).or_insert((p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]));
            }
        }
    }

    // Where the painted line itself is mapped, a point on it needs no bar of its own.
    let painted: HashSet<i64> = all.iter().filter(|e| is_way(e) && kind(e) == "holding_position").flat_map(|e| ids(e)).collect();

    let mut out: Map<String, Value> = Map::new();
    let mut add = |layer: &str, geometry: Value, props: Value| {
        let l = out.entry(layer.to_string()).or_insert_with(|| json!({"type":"FeatureCollection","features":[]}));
        l["features"].as_array_mut().unwrap().push(json!({"type":"Feature","geometry":geometry,"properties":props}));
    };
    for e in all {
        let p = e.get("geometry").map(points).unwrap_or_default();
        let line = json!({"type":"LineString","coordinates":coords(&p)});
        match kind(e).as_str() {
            "taxiway" | "taxilane" if is_way(e) && p.len() > 1 => {
                let (name, colour) = name_and_colour(e);
                let width = tag(e, "width").split_whitespace().next().and_then(|w| w.parse::<f64>().ok()).filter(|w| (5.0..=90.0).contains(w));
                match colour {
                    Some(c) => add("colourline", line, json!({"idlin":name,"colour":c})),
                    None => add("taxiwayguidanceline", line, json!({"idlin":(!name.is_empty()).then_some(name),"width":width})),
                }
            }
            "parking_position" if is_way(e) && p.len() > 1 => {
                let (n, id) = (ids(e), tag(e, "ref"));
                add("standguidanceline", line, json!({"idstd":(!id.is_empty()).then_some(&id)}));
                if !id.is_empty() {
                    // The end that is not on the taxiway is where the aircraft stands.
                    let first = n.last().is_some_and(|i| on_taxiway.contains(i)) && !n.first().is_some_and(|i| on_taxiway.contains(i));
                    let at = if first { p[0] } else { p[p.len() - 1] };
                    add("parkingstandlocation", json!({"type":"Point","coordinates":[at.0, at.1]}), json!({"idstd":id}));
                }
            }
            "holding_position" => {
                // Those before a runway; the intermediate ones are on almost every junction.
                if tag(e, "holding_position:type").eq_ignore_ascii_case("intermediate") || tag(e, "holding_position:type").is_empty() {
                    continue;
                }
                if is_way(e) && p.len() > 1 {
                    add("taxiwayholdingposition", line, json!({}));
                } else if e.get("id").and_then(Value::as_i64).is_some_and(|i| painted.contains(&i)) {
                    continue;
                } else if let (Some(lat), Some(lon), Some((a, b))) = (e.get("lat").and_then(Value::as_f64), e.get("lon").and_then(Value::as_f64), e.get("id").and_then(Value::as_i64).and_then(|i| heading.get(&i))) {
                    let kx = 111_320.0 * lat.to_radians().cos();
                    let (dx, dy) = ((b.0 - a.0) * kx, (b.1 - a.1) * 111_133.0);
                    let l = dx.hypot(dy);
                    if l > 0.0 {
                        let (ox, oy) = (-dy / l * HOLD_HALF_M / kx, dx / l * HOLD_HALF_M / 111_133.0);
                        add("taxiwayholdingposition", json!({"type":"LineString","coordinates":[[lon - ox, lat - oy], [lon + ox, lat + oy]]}), json!({}));
                    }
                }
            }
            "apron" => areas(e).into_iter().for_each(|g| add("apronelement", g, json!({}))),
            k if k == "terminal" || k == "hangar" || matches!(tag(e, "building").as_str(), "terminal" | "hangar") => {
                let terminal = k == "terminal" || tag(e, "building") == "terminal";
                let name = tag(e, "name");
                for (i, g) in areas(e).into_iter().enumerate() {
                    // Hangars are drawn, not named: their names are long and crowd the stands.
                    add("verticalpolygonalstructure", g, json!({"plysttyp":if terminal { 1 } else { 0 },"ident":(terminal && i == 0 && !name.is_empty()).then(|| super::server::short_building_name(&name))}));
                }
            }
            _ => {}
        }
    }
    Ok(Value::Object(out))
}

/// Today's layers within `bbox` (west, south, east, north), from `dir` or the network.
pub fn of(dir: &Path, icao: &str, bbox: [f64; 4]) -> Result<Value> {
    let file = dir.join(FILE);
    let kept = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < KEEP);
    if let (Some(v), true) = (&kept, fresh) {
        return Ok(v.clone());
    }
    let [w, s, e, n] = bbox;
    // The built airport's box ends at its pavement as it was: new pavement lies beyond it.
    let bb = format!("({:.5},{:.5},{:.5},{:.5})", s - 0.006, w - 0.009, n + 0.006, e + 0.009);
    let q = format!(
        "[out:json][timeout:25];(way[\"aeroway\"~\"^(taxiway|taxilane|parking_position|apron|terminal|hangar|holding_position)$\"]{bb};relation[\"aeroway\"~\"^(apron|terminal|hangar)$\"]{bb};node[\"aeroway\"=\"holding_position\"]{bb};way[\"building\"~\"^(terminal|hangar)$\"]{bb};);out body geom;"
    );
    let mut last = anyhow!("no server asked");
    for url in DEFAULT_MIRRORS {
        // Short: the built airport is on the display already, and this comes on top.
        match Http::new(30, 0).post_form_text_once(url, &[("data", q.as_str())]).and_then(|t| to_layers(&t)) {
            Ok(v) => {
                // Only beside an airport that is kept: a folder of its own would read as one half built.
                if dir.join("manifest.json").is_file() {
                    let _ = std::fs::write(&file, v.to_string());
                }
                let count = |l: &str| v[l]["features"].as_array().map_or(0, Vec::len);
                crate::term::info(&format!("[{icao}] Up to date from OpenStreetMap: {} taxi lines, {} blue and orange, {} stands", count("taxiwayguidanceline"), count("colourline"), count("parkingstandlocation")));
                return Ok(v);
            }
            Err(e) => last = e,
        }
    }
    kept.ok_or(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todays_ground_is_read_from_openstreetmap() {
        let osm = r#"{"elements":[
          {"type":"way","id":1,"nodes":[1,2,3],"tags":{"aeroway":"taxiway","ref":"N3 Center","width":"30"},"geometry":[{"lat":48.0,"lon":11.0},{"lat":48.0,"lon":11.001},{"lat":48.0,"lon":11.002}]},
          {"type":"way","id":2,"nodes":[4,5],"tags":{"aeroway":"taxiway","colour":"orange","ref":"W1"},"geometry":[{"lat":48.1,"lon":11.1},{"lat":48.2,"lon":11.1}]},
          {"type":"way","id":3,"nodes":[6,7],"tags":{"aeroway":"taxiway","ref":"n/ BLUE"},"geometry":[{"lat":48.1,"lon":11.1},{"lat":48.2,"lon":11.1}]},
          {"type":"way","id":4,"nodes":[9,3],"tags":{"aeroway":"parking_position","ref":"201"},"geometry":[{"lat":48.001,"lon":11.002},{"lat":48.0,"lon":11.002}]},
          {"type":"node","id":2,"lat":48.0,"lon":11.001,"tags":{"aeroway":"holding_position","holding_position:type":"runway"}},
          {"type":"way","id":90,"nodes":[91,4,92],"tags":{"aeroway":"holding_position","holding_position:type":"runway"},"geometry":[{"lat":47.9999,"lon":11.003},{"lat":48.0,"lon":11.003},{"lat":48.0001,"lon":11.003}]},
          {"type":"node","id":4,"lat":48.0,"lon":11.003,"tags":{"aeroway":"holding_position","holding_position:type":"runway"}},
          {"type":"node","id":3,"lat":48.0,"lon":11.002,"tags":{"aeroway":"holding_position","holding_position:type":"intermediate"}},
          {"type":"relation","id":5,"tags":{"aeroway":"terminal","name":"Terminal 3"},"members":[
            {"type":"way","role":"outer","geometry":[{"lat":1,"lon":1},{"lat":1,"lon":2},{"lat":2,"lon":2}]},
            {"type":"way","role":"outer","geometry":[{"lat":1,"lon":1},{"lat":2,"lon":1},{"lat":2,"lon":2}]}]}]}"#;
        let v = to_layers(osm).unwrap();
        let of = |l: &str| v[l]["features"].as_array().cloned().unwrap_or_default();
        assert_eq!(of("taxiwayguidanceline").len(), 1);
        assert_eq!(of("taxiwayguidanceline")[0]["properties"], json!({"idlin":"N3","width":30.0}));
        let colours: Vec<String> = of("colourline").iter().map(|f| format!("{} {}", f["properties"]["idlin"].as_str().unwrap(), f["properties"]["colour"].as_str().unwrap())).collect();
        assert_eq!(colours, ["W1 orange", "N blue"]);
        assert_eq!(of("parkingstandlocation")[0]["geometry"]["coordinates"], json!([11.002, 48.001]), "the end away from the taxiway");
        let holds = of("taxiwayholdingposition");
        assert_eq!(holds.len(), 2, "the runway's only, and a painted line once");
        let bar = &holds[0]["geometry"]["coordinates"];
        assert!((bar[0][0].as_f64().unwrap() - 11.001).abs() < 1e-9 && (bar[0][1].as_f64().unwrap() - 48.0).abs() > 1e-4, "across the taxiway: {bar}");
        let hall = &of("verticalpolygonalstructure")[0];
        assert_eq!(hall["properties"]["ident"], "Terminal 3");
        assert_eq!(hall["geometry"]["coordinates"][0].as_array().unwrap().len(), 5, "the halves of its outline joined");
        assert!(to_layers("<html>busy</html>").is_err());
        assert!(to_layers(r#"{"elements":[],"remark":"runtime error: Query timed out"}"#).is_err());
    }
}
