// FX OANS: the airport moving map on the ND. Own code: draws the airport the FX OANS program
// serves, with every taxiway named along its own line. No simulator calls in this file, so
// it runs in any browser for testing; oans-gauge.js connects it to the simulator.
(function (root) {
    "use strict";
    var NM = 1852;
    var FONT = "'AMDB B612', 'B612 Mono', 'Roboto Mono', monospace";
    // The colours of an Airbus airport map: black ground, grey pavement, white runway paint,
    // yellow taxiways, cyan ranges, the aircraft in magenta.
    var C = {
        ground: "#000000", water: "#0c2236", road: "#17181a", shoulder: "#1d1f21", apron: "#2f3235",
        stand: "#383c40", taxiway: "#5d6165", runway: "#26282a", runwayEdge: "#ffffff", mark: "#ffffff",
        line: "#c9b400", standLine: "#6e6620", exit: "#c9b400", hold: "#ff2a1a", building: "#2b5f73",
        terminal: "#3d8ba6", closed: "#8a3a2f", twyText: "#ffff00", rwyText: "#ffffff", standText: "#c8ccd0",
        bldText: "#00ffff", own: "#ff94ff", lubber: "#ffff00", ink: "#ffffff", green: "#00ff00", cyan: "#00ffff",
        amber: "#ff9a00", lineOrange: "#ff8c1a", lineBlue: "#4aa3ff", ring: "#ffffff"
    };
    var LAYERS = ["aerodromereferencepoint", "water", "serviceroad", "taxiwayshoulder", "runwayshoulder", "apronelement", "parkingstandarea",
        "deicingarea", "taxiwayelement", "blastpad", "stopway", "runwaydisplacedarea", "runwayelement", "runwaymarking", "paintedcenterline",
        "standguidanceline", "taxiwayguidanceline", "runwayexitline", "taxiwayholdingposition", "constructionarea",
        "verticalpolygonalstructure", "runwaythreshold", "parkingstandlocation"];

    function eachLine(g, f) {
        if (!g) { return; }
        if (g.type === "LineString") { f(g.coordinates); }
        else if (g.type === "MultiLineString" || g.type === "Polygon") { g.coordinates.forEach(f); }
        else if (g.type === "MultiPolygon") { g.coordinates.forEach(function (p) { p.forEach(f); }); }
    }
    function dist(a, b) { var x = a[0] - b[0], y = a[1] - b[1]; return Math.sqrt(x * x + y * y); }
    function segDist(p, a, b) {
        var dx = b[0] - a[0], dy = b[1] - a[1], l = dx * dx + dy * dy;
        var t = l > 0 ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l)) : 0;
        return dist(p, [a[0] + t * dx, a[1] + t * dy]);
    }
    function inRing(p, r) {
        var hit = false;
        for (var i = 0, j = r.length - 1; i < r.length; j = i++) {
            if ((r[i][1] > p[1]) !== (r[j][1] > p[1]) && p[0] < (r[j][0] - r[i][0]) * (p[1] - r[i][1]) / (r[j][1] - r[i][1]) + r[i][0]) { hit = !hit; }
        }
        return hit;
    }

    /** One airport in metres east and north of its reference point. */
    function Airport(icao, body) {
        var self = this;
        this.icao = icao;
        var arp = body.aerodromereferencepoint && body.aerodromereferencepoint.features[0];
        var first = null;
        if (arp) { first = arp.geometry.coordinates; }
        else {
            LAYERS.some(function (n) {
                return ((body[n] && body[n].features) || []).some(function (f) { eachLine(f.geometry, function (l) { first = first || l[0]; }); return !!first; });
            });
        }
        if (!first) { throw new Error("no geometry"); }
        if (arp) {
            this.iata = arp.properties.iata || "";
            this.name = String(arp.properties.name || "").toUpperCase();
        }
        this.lon0 = first[0]; this.lat0 = first[1];
        this.kx = 111319.49 * Math.cos(this.lat0 * Math.PI / 180); this.ky = 111132.95;
        this.layers = {};
        LAYERS.forEach(function (name) {
            self.layers[name] = self._layer(body[name]);
        });
        this._names();
    }
    /** A served layer in metres: each feature's properties, lines, box and point. */
    Airport.prototype._layer = function (fc) {
        var self = this;
        return ((fc && fc.features) || []).map(function (f) {
            var lines = [], box = [1e9, 1e9, -1e9, -1e9];
            eachLine(f.geometry, function (l) {
                lines.push(l.map(function (c) {
                    var p = self.xy(c[1], c[0]);
                    box[0] = Math.min(box[0], p[0]); box[1] = Math.min(box[1], p[1]); box[2] = Math.max(box[2], p[0]); box[3] = Math.max(box[3], p[1]);
                    return p;
                }));
            });
            var pt = f.geometry && f.geometry.type === "Point" ? self.xy(f.geometry.coordinates[1], f.geometry.coordinates[0]) : null;
            return { p: f.properties || {}, lines: lines, box: box, pt: pt };
        });
    };
    /** Lay OpenStreetMap's present state over the airport as it was built. The built one's taxi
     *  lines, names, stands and holding positions give way where OpenStreetMap has about as
     *  much, so that an airport it hardly knows keeps what there is. */
    Airport.prototype.update = function (live) {
        var self = this, now = {}, L = this.layers;
        ["taxiwayguidanceline", "taxiwayholdingposition", "standguidanceline", "parkingstandlocation", "apronelement", "verticalpolygonalstructure"].forEach(function (n) { now[n] = self._layer(live[n]); });
        var named = function (list) {
            var t = 0;
            list.forEach(function (f) { if (f.p.idlin) { f.lines.forEach(function (l) { for (var i = 1; i < l.length; i++) { t += dist(l[i - 1], l[i]); } }); } });
            return t;
        };
        var had = named(L.taxiwayguidanceline), has = named(now.taxiwayguidanceline);
        if (has > 0 && has >= had * 0.5) {
            L.taxiwayguidanceline = now.taxiwayguidanceline;
            // Drawn as pavement too: a taxiway newer than the built airport has none there.
            this.paths = now.taxiwayguidanceline;
            L.runwayexitline = [];
            // A building site of the built airport's day may long be a taxiway.
            L.constructionarea = [];
            if (now.taxiwayholdingposition.length >= L.taxiwayholdingposition.length * 0.5) { L.taxiwayholdingposition = now.taxiwayholdingposition; }
        }
        if (now.parkingstandlocation.length && now.parkingstandlocation.length >= L.parkingstandlocation.length * 0.5) {
            L.parkingstandlocation = now.parkingstandlocation; L.standguidanceline = now.standguidanceline;
        }
        L.apronelement = now.apronelement.concat(L.apronelement);
        if (now.verticalpolygonalstructure.some(function (b) { return b.p.ident; })) {
            L.verticalpolygonalstructure.forEach(function (b) { if (/terminal/i.test(b.p.ident || "")) { b.p.ident = null; } });
        }
        L.verticalpolygonalstructure = L.verticalpolygonalstructure.concat(now.verticalpolygonalstructure);
        this._names();
        this.addColours(live.colourline);
    };
    Airport.prototype.xy = function (lat, lon) { return [(lon - this.lon0) * this.kx, (lat - this.lat0) * this.ky]; };
    Airport.prototype._names = function () {
        // Places a taxiway's name can go: along its line, the best first -- those far from
        // other taxiways and runways, so that a name is not read as its neighbour's.
        var by = {}, grid = {}, CELL = 60, runways = this.layers.runwayelement;
        this.layers.taxiwayguidanceline.forEach(function (f) {
            var id = f.p.idlin && String(f.p.idlin).trim();
            if (!id) { return; }
            f.lines.forEach(function (l) {
                for (var i = 1; i < l.length; i++) {
                    var d = dist(l[i - 1], l[i]), n = Math.max(1, Math.round(d / 15));
                    for (var k = 0; k < n; k++) {
                        var t = (k + 0.5) / n, p = [l[i - 1][0] + (l[i][0] - l[i - 1][0]) * t, l[i - 1][1] + (l[i][1] - l[i - 1][1]) * t];
                        (by[id] = by[id] || []).push({ at: p, clear: CELL });
                        var key = Math.floor(p[0] / CELL) + "," + Math.floor(p[1] / CELL);
                        (grid[key] = grid[key] || []).push([id, p]);
                    }
                }
            });
        });
        this.twy = Object.keys(by).map(function (id) {
            var pts = by[id], mx = 0, my = 0;
            pts.forEach(function (c) {
                mx += c.at[0] / pts.length; my += c.at[1] / pts.length;
                var gx = Math.floor(c.at[0] / CELL), gy = Math.floor(c.at[1] / CELL);
                for (var x = gx - 1; x <= gx + 1; x++) {
                    for (var y = gy - 1; y <= gy + 1; y++) {
                        (grid[x + "," + y] || []).forEach(function (o) { if (o[0] !== id) { c.clear = Math.min(c.clear, dist(c.at, o[1])); } });
                    }
                }
                runways.forEach(function (r) {
                    if (c.at[0] < r.box[0] - CELL || c.at[0] > r.box[2] + CELL || c.at[1] < r.box[1] - CELL || c.at[1] > r.box[3] + CELL || !r.lines[0]) { return; }
                    if (inRing(c.at, r.lines[0])) { c.clear = 0; return; }
                    for (var i = 1; i < r.lines[0].length; i++) { c.clear = Math.min(c.clear, segDist(c.at, r.lines[0][i - 1], r.lines[0][i])); }
                });
            });
            pts.sort(function (a, b) { return (b.clear - a.clear) || (dist(a.at, [mx, my]) - dist(b.at, [mx, my])); });
            return { id: id, pts: pts };
        }).sort(function (a, b) { return a.pts.length - b.pts.length; });
    };
    /** The blue and orange taxi lines, which come after the airport and from elsewhere. */
    Airport.prototype.addColours = function (fc) {
        var self = this, by = {};
        this.colours = ((fc && fc.features) || []).map(function (f) {
            var box = [1e9, 1e9, -1e9, -1e9], id = String(f.properties.idlin || ""), colour = f.properties.colour === "blue" ? "blue" : "orange";
            var line = f.geometry.coordinates.map(function (c) {
                var p = self.xy(c[1], c[0]);
                box[0] = Math.min(box[0], p[0]); box[1] = Math.min(box[1], p[1]); box[2] = Math.max(box[2], p[0]); box[3] = Math.max(box[3], p[1]);
                return p;
            });
            var t = by[id + colour] = by[id + colour] || { id: id, colour: colour, pts: [] };
            for (var i = 1; i < line.length; i++) {
                var n = Math.max(1, Math.round(dist(line[i - 1], line[i]) / 15));
                for (var k = 0; k < n; k++) { var s = (k + 0.5) / n; t.pts.push([line[i - 1][0] + (line[i][0] - line[i - 1][0]) * s, line[i - 1][1] + (line[i][1] - line[i - 1][1]) * s]); }
            }
            return { id: id, colour: colour, line: line, box: box };
        });
        this.colourNames = Object.keys(by).map(function (k) { return by[k]; }).filter(function (t) { return t.id && t.pts.length; });
    };
    /** The runway or taxiway under a point, for the "you are here" line. */
    Airport.prototype.under = function (p) {
        var hit = null;
        this.layers.runwayelement.some(function (r) { if (r.lines[0] && inRing(p, r.lines[0])) { hit = { kind: "RWY", id: r.p.idrwy }; } return !!hit; });
        if (hit) { return hit; }
        var best = 35, id = null;
        this.layers.taxiwayguidanceline.forEach(function (f) {
            if (!f.p.idlin || p[0] < f.box[0] - best || p[0] > f.box[2] + best || p[1] < f.box[1] - best || p[1] > f.box[3] + best) { return; }
            f.lines.forEach(function (l) { for (var i = 1; i < l.length; i++) { var d = segDist(p, l[i - 1], l[i]); if (d < best) { best = d; id = f.p.idlin; } } });
        });
        // On a blue or orange line, when it is nearer than half the way to its neighbour.
        var on = 9, which = null;
        (this.colours || []).forEach(function (f) {
            if (p[0] < f.box[0] - on || p[0] > f.box[2] + on || p[1] < f.box[1] - on || p[1] > f.box[3] + on) { return; }
            for (var i = 1; i < f.line.length; i++) { var d = segDist(p, f.line[i - 1], f.line[i]); if (d < on && d <= best + 1) { on = d; which = f; } }
        });
        if (which) { return { kind: "TWY", id: ((which.id || id || "") + " " + which.colour.toUpperCase()).trim(), colour: which.colour }; }
        return id ? { kind: "TWY", id: id } : null;

    };

    function OansMap(canvas) {
        this.canvas = canvas; this.ctx = canvas.getContext("2d");
        this.sheet = document.createElement("canvas"); this.sctx = this.sheet.getContext("2d");
        this.airport = null; this.drawn = null; this.labels = [];
    }
    OansMap.prototype.setAirport = function (a) { this.airport = a; this.drawn = null; };
    /** w and h in layout pixels; k real pixels to each, for a display drawn sharper than that. */
    OansMap.prototype.resize = function (w, h, k) {
        k = k || 1;
        if (this.w === w && this.h === h && this.k === k) { return; }
        this.w = w; this.h = h; this.k = k; this.canvas.width = w * k; this.canvas.height = h * k;
        this.size = Math.ceil(Math.sqrt(w * w + h * h) * 1.35);
        this.sheet.width = this.size * k; this.sheet.height = this.size * k; this.drawn = null;
    };
    /** The ground, north up, on a sheet larger than the display: turned and slid under the
     *  aircraft every frame, and drawn again only once it no longer covers the display. */
    OansMap.prototype._sheet = function (centre, scale) {
        var c = this.sctx, n = this.size, a = this.airport, half = n / 2 / scale;
        var view = [centre[0] - half, centre[1] - half, centre[0] + half, centre[1] + half];
        var k = this.k;
        c.setTransform(k, 0, 0, k, 0, 0); c.fillStyle = C.ground; c.fillRect(0, 0, n, n);
        c.setTransform(scale * k, 0, 0, -scale * k, (n / 2 - centre[0] * scale) * k, (n / 2 + centre[1] * scale) * k);
        c.lineJoin = "round"; c.lineCap = "butt";
        function trace(name, pick) {
            var any = false; c.beginPath();
            a.layers[name].forEach(function (f) {
                if (f.box[2] < view[0] || f.box[0] > view[2] || f.box[3] < view[1] || f.box[1] > view[3] || (pick && !pick(f))) { return; }
                f.lines.forEach(function (l) { any = true; c.moveTo(l[0][0], l[0][1]); for (var i = 1; i < l.length; i++) { c.lineTo(l[i][0], l[i][1]); } });
            });
            return any;
        }
        // Each area on its own: even-odd is for its holes, and would cancel out two that overlap.
        function fill(name, colour, pick) {
            c.fillStyle = colour;
            a.layers[name].forEach(function (f) {
                if (f.box[2] < view[0] || f.box[0] > view[2] || f.box[3] < view[1] || f.box[1] > view[3] || (pick && !pick(f))) { return; }
                c.beginPath(); f.lines.forEach(function (l) { c.moveTo(l[0][0], l[0][1]); for (var i = 1; i < l.length; i++) { c.lineTo(l[i][0], l[i][1]); } });
                c.fill("evenodd");
            });
        }
        function stroke(name, colour, px, metres, pick) { if (trace(name, pick)) { c.strokeStyle = colour; c.lineWidth = Math.max(px / scale, metres || 0); c.stroke(); } }
        var isArea = function (f) { var l = f.lines[0]; return l && l.length > 3 && l[0][0] === l[l.length - 1][0] && l[0][1] === l[l.length - 1][1]; };
        var isLine = function (f) { return !isArea(f); };
        var near = scale > 0.25, close = scale > 0.6;
        fill("water", C.water);
        if (near) { fill("serviceroad", C.road, isArea); stroke("serviceroad", C.road, 1, 6, isLine); }
        fill("taxiwayshoulder", C.shoulder); fill("runwayshoulder", C.shoulder);
        (a.paths || []).forEach(function (f) {
            if (f.box[2] < view[0] - 50 || f.box[0] > view[2] + 50 || f.box[3] < view[1] - 50 || f.box[1] > view[3] + 50) { return; }
            c.beginPath(); f.lines.forEach(function (l) { l.forEach(function (p, i) { if (i) { c.lineTo(p[0], p[1]); } else { c.moveTo(p[0], p[1]); } }); });
            c.strokeStyle = C.taxiway; c.lineWidth = Math.max(f.p.width || 24, 1.5 / scale); c.lineCap = "round"; c.stroke(); c.lineCap = "butt";
        });
        fill("apronelement", C.apron);
        if (near) { fill("parkingstandarea", C.stand); }
        fill("deicingarea", "#34504f");
        fill("taxiwayelement", C.taxiway); stroke("taxiwayelement", C.taxiway, 1);
        fill("blastpad", "#3a3a2a"); fill("stopway", "#3a3a2a"); fill("runwaydisplacedarea", "#14181a");
        fill("runwayelement", C.runway); stroke("runwayelement", C.runwayEdge, 2);
        if (near) { fill("runwaymarking", C.mark, isArea); stroke("runwaymarking", C.mark, 1, 0.9, isLine); }
        stroke("paintedcenterline", C.mark, 1.2, 0.9, isLine); fill("paintedcenterline", C.mark, isArea);
        if (close) { stroke("standguidanceline", C.standLine, 1); }
        if (near) { stroke("taxiwayguidanceline", C.line, 1.2, 0.4); stroke("runwayexitline", C.exit, 1.2, 0.4); }
        (a.colours || []).forEach(function (f) {
            if (f.box[2] < view[0] || f.box[0] > view[2] || f.box[3] < view[1] || f.box[1] > view[3]) { return; }
            c.beginPath(); f.line.forEach(function (p, i) { if (i) { c.lineTo(p[0], p[1]); } else { c.moveTo(p[0], p[1]); } });
            // On black, so that the two read apart from the yellow line between them.
            c.strokeStyle = "#000000"; c.lineWidth = (near ? 4.6 : 3) / scale; c.stroke();
            c.strokeStyle = f.colour === "blue" ? C.lineBlue : C.lineOrange; c.lineWidth = (near ? 2.6 : 1.8) / scale; c.stroke();
        });
        stroke("taxiwayholdingposition", C.hold, near ? 3 : 2);
        fill("constructionarea", "rgba(138,58,47,0.45)"); stroke("constructionarea", C.closed, 1.5);
        fill("verticalpolygonalstructure", C.building, function (f) { return Number(f.p.plysttyp) !== 1; });
        fill("verticalpolygonalstructure", C.terminal, function (f) { return Number(f.p.plysttyp) === 1; });
        this._place(view, scale);
        this.drawn = { centre: centre, scale: scale };
    };
    /** Which names are shown and where, for this scale. Names stay upright while the map
     *  turns, so they are kept apart as circles, whatever way up they come to be. */
    OansMap.prototype._place = function (view, scale) {
        var a = this.airport, put = [], self = this;
        var inside = function (p) { return p[0] > view[0] && p[0] < view[2] && p[1] > view[1] && p[1] < view[3]; };
        var free = function (p, r) { return put.every(function (o) { return dist(p, o.at) * scale > r + o.r; }); };
        var add = function (kind, text, at, size, r) { put.push({ kind: kind, text: String(text), at: at, size: size, r: r }); };
        a.layers.runwaythreshold.forEach(function (t) { if (t.pt && t.p.idthr) { add("rwy", t.p.idthr, t.pt, 23, 32); } });
        var size = scale > 0.6 ? 27 : scale > 0.18 ? 23 : 18;
        var radius = function (id) { return Math.max(size * 0.75, String(id).length * size * 0.33 + 3); };
        // Every taxiway once before any is named again, the short ones first: a connector has
        // one place its name can go.
        var again = [];
        a.twy.forEach(function (t) {
            var r = radius(t.id), need = Math.min(8, 9 / scale);
            for (var i = 0; i < t.pts.length; i++) {
                if (inside(t.pts[i].at) && t.pts[i].clear >= need && free(t.pts[i].at, r)) { add("twy", t.id, t.pts[i].at, size, r); again.push(t); return; }
            }
        });
        if (scale > 0.18) {
            (a.colourNames || []).forEach(function (t) {
                var r = radius(t.id), own = [];
                t.pts.forEach(function (p) {
                    if (inside(p) && own.every(function (o) { return dist(o, p) * scale > 240; }) && free(p, r)) { add(t.colour, t.id, p, size, r); own.push(p); }
                });
            });
        }
        again.forEach(function (t) {
            var r = radius(t.id), own = put.filter(function (o) { return o.kind === "twy" && o.text === String(t.id); });
            t.pts.forEach(function (c) {
                if (c.clear * scale > 14 && inside(c.at) && own.every(function (o) { return dist(o.at, c.at) * scale > 210; }) && free(c.at, r)) {
                    add("twy", t.id, c.at, size, r); own.push(put[put.length - 1]);
                }
            });
        });
        a.layers.verticalpolygonalstructure.forEach(function (b) {
            if (!b.p.ident || !b.lines[0]) { return; }
            var at = b.p.centroid && b.p.centroid.coordinates ? a.xy(b.p.centroid.coordinates[1], b.p.centroid.coordinates[0]) : [(b.box[0] + b.box[2]) / 2, (b.box[1] + b.box[3]) / 2];
            var r = String(b.p.ident).length * 4.2;
            if (scale > 0.12 && inside(at) && free(at, r)) { add("bld", String(b.p.ident).toUpperCase(), at, 14, r); }
        });
        if (scale > 0.55) {
            a.layers.parkingstandlocation.forEach(function (s) {
                if (s.pt && s.p.idstd && inside(s.pt) && free(s.pt, 13)) { add("std", s.p.idstd, s.pt, 13, 13); }
            });
        }
        self.labels = put;
    };

    /**
     * state: { lat, lon, hdg (true), gs, mode: "PLAN"|"ARC"|"NAV", range (NM), message }
     */
    OansMap.prototype.draw = function (s) {
        var c = this.ctx, w = this.w, h = this.h, a = this.airport, k = this.k;
        c.setTransform(k, 0, 0, k, 0, 0); c.fillStyle = C.ground; c.fillRect(0, 0, w, h);
        var arc = s.mode === "ARC", plan = s.mode === "PLAN";
        var cx = w / 2, cy = arc ? h * 0.80 : h * 0.52;
        // The selected range reaches the outer ring in ARC; in NAV and PLAN, across the rose.
        var ring = arc ? h * 0.66 : Math.min(w, h) * 0.41;
        var scale = ring / (s.range * NM * (arc ? 1 : 0.5));
        var own = a ? a.xy(s.lat, s.lon) : [0, 0], rot = plan ? 0 : s.hdg * Math.PI / 180;
        var centre = plan && a && dist(own, [0, 0]) > 12000 ? [0, 0] : own;
        var sin = Math.sin(rot), cos = Math.cos(rot);
        var screen = function (p) { var x = (p[0] - centre[0]) * scale, y = (p[1] - centre[1]) * scale; return [cx + x * cos - y * sin, cy - (x * sin + y * cos)]; };
        if (a) {
            // The sheet is laid round the middle of the display, which in ARC is well ahead.
            var up = (cy - h / 2) / scale, mid = [centre[0] + up * sin, centre[1] + up * cos], d = this.drawn;
            var slack = (this.size - Math.sqrt(w * w + h * h)) / 2 / scale;
            if (!d || d.scale !== scale || dist(d.centre, mid) > slack * 0.9) { this._sheet(mid, scale); d = this.drawn; }
            var at = screen(d.centre);
            c.translate(at[0], at[1]); c.rotate(-rot); c.drawImage(this.sheet, -this.size / 2, -this.size / 2, this.size, this.size); c.setTransform(k, 0, 0, k, 0, 0);
            this._labels(screen);
        }
        this._rings(cx, cy, ring, s, arc, plan);
        if (a) { this._own(screen(own), plan ? s.hdg * Math.PI / 180 : 0); }
        this._bars(s, a, a ? a.under(own) : null);
    };
    OansMap.prototype._labels = function (screen) {
        var c = this.ctx, w = this.w, h = this.h;
        c.textAlign = "center"; c.textBaseline = "middle"; c.lineJoin = "round";
        for (var i = this.labels.length - 1; i >= 0; i--) {
            var l = this.labels[i], p = screen(l.at);
            if (p[0] < -40 || p[0] > w + 40 || p[1] < -20 || p[1] > h + 20) { continue; }
            c.font = l.size + "px " + FONT;
            if (l.kind === "rwy") {
                var bw = c.measureText(l.text).width + 10, bh = l.size + 6;
                c.fillStyle = "#000000"; c.fillRect(p[0] - bw / 2, p[1] - bh / 2, bw, bh);
                c.strokeStyle = C.rwyText; c.lineWidth = 2; c.strokeRect(p[0] - bw / 2, p[1] - bh / 2, bw, bh);
                c.fillStyle = C.rwyText;
            } else {
                // Black round the letters keeps them readable on pavement and on lines.
                c.strokeStyle = "#000000"; c.lineWidth = l.kind === "bld" || l.kind === "std" ? 4 : 7; c.strokeText(l.text, p[0], p[1]);
                c.fillStyle = l.kind === "twy" ? C.twyText : l.kind === "blue" ? C.lineBlue : l.kind === "orange" ? C.lineOrange : l.kind === "bld" ? C.bldText : C.standText;
            }
            c.fillText(l.text, p[0], p[1] + 1);
        }
    };
    OansMap.prototype._rings = function (cx, cy, ring, s, arc, plan) {
        var c = this.ctx, k, a0 = arc ? -Math.PI * 0.86 : 0, a1 = arc ? -Math.PI * 0.14 : Math.PI * 2;
        c.strokeStyle = C.ring; c.lineWidth = 2; c.setLineDash([12, 12]);
        c.beginPath(); c.arc(cx, cy, ring / 2, a0, a1); c.stroke(); c.setLineDash([]);
        c.lineWidth = 2.4; c.beginPath(); c.arc(cx, cy, ring, a0, a1); c.stroke();
        var hdg = plan ? 0 : s.hdg;
        c.fillStyle = C.ink; c.textAlign = "center"; c.textBaseline = "middle";
        for (k = 0; k < 72; k++) {
            var rel = ((k * 5 - hdg + 540) % 360) - 180;
            if (arc && Math.abs(rel) > 50) { continue; }
            var ten = k % 2 === 0, thirty = k % 6 === 0;
            c.save(); c.translate(cx, cy); c.rotate(rel * Math.PI / 180);
            if (!plan || thirty) { c.lineWidth = 2.4; c.beginPath(); c.moveTo(0, -ring); c.lineTo(0, -ring - (ten ? 16 : 9)); c.stroke(); }
            // The figures turn with the rose, as on the display they are modelled on.
            if (ten && (arc || thirty)) {
                c.font = (thirty ? 27 : 19) + "px " + FONT;
                c.fillText(plan ? ["N", "3", "6", "E", "12", "15", "S", "21", "24", "W", "30", "33"][k / 6] : String(k / 2), 0, -ring - (thirty ? 32 : 28));
            }
            c.restore();
        }
        if (!arc && !plan) {
            // The fixed marks every 45 degrees round the rose.
            for (k = 1; k < 8; k++) {
                c.save(); c.translate(cx, cy); c.rotate(k * Math.PI / 4); c.fillStyle = C.ink;
                c.beginPath(); c.moveTo(0, -ring - 2); c.lineTo(-8, -ring - 17); c.lineTo(8, -ring - 17); c.closePath(); c.fill(); c.restore();
            }
        }
        c.fillStyle = C.cyan; c.font = "22px " + FONT;
        var full = s.range / (arc ? 1 : 2), a = arc ? -0.70 : -2.25, self = this;
        [0.5, 1].forEach(function (f) {
            var x = cx + Math.sin(a) * ring * f, y = cy - Math.cos(a) * ring * f, t = String(Math.round(full * f * 1000) / 1000);
            x = Math.max(34, Math.min(self.w - 34, x));
            var tw = c.measureText(t).width + 8; c.fillStyle = "#000000"; c.fillRect(x - tw / 2, y - 13, tw, 25); c.fillStyle = C.cyan; c.fillText(t, x, y);
        });
        if (!plan) {
            c.strokeStyle = C.lubber; c.lineWidth = 5; c.lineCap = "butt"; c.beginPath(); c.moveTo(cx, cy - ring - 18); c.lineTo(cx, cy - ring + 18); c.stroke();
        }
    };
    /** The aircraft as Airbus draws it on this map: fuselage, wings and tailplane as bars, nose
     *  up, crossing where the aircraft is. The same size at every range. */
    OansMap.prototype._own = function (p, rot) {
        var c = this.ctx;
        c.save(); c.translate(p[0], p[1]); c.rotate(rot); c.lineCap = "round";
        [["#000000", 12], [C.own, 8]].forEach(function (k) {
            c.strokeStyle = k[0]; c.lineWidth = k[1]; c.beginPath();
            c.moveTo(0, -29); c.lineTo(0, 41); c.moveTo(-40, 0); c.lineTo(40, 0); c.moveTo(-12, 31); c.lineTo(12, 31); c.stroke();
        });
        c.restore();
    };
    OansMap.prototype._bars = function (s, a, here) {
        var c = this.ctx, w = this.w, h = this.h;
        var write = function (text, x, y, size, colour, align) {
            c.font = size + "px " + FONT; c.textAlign = align || "left"; c.textBaseline = "alphabetic";
            c.strokeStyle = "#000000"; c.lineWidth = 7; c.strokeText(text, x, y); c.fillStyle = colour; c.fillText(text, x, y);
            return c.measureText(text).width;
        };
        var x = 14 + write("GS", 14, 32, 18, C.ink);
        x += 6 + write(String(Math.round(s.gs)), x + 6, 32, 25, C.green);
        x += 18; x += write("TAS", x, 32, 18, C.ink); write(s.tas > 30 ? String(Math.round(s.tas)) : "---", x + 6, 32, 25, C.green);
        if (s.windSpeed >= 1) {
            var from = (Math.round(s.windDir) % 360) || 360;
            write(("00" + from).slice(-3) + "/" + Math.round(s.windSpeed), 14, 62, 23, C.green);
            c.save(); c.translate(34, 92); c.rotate((from + 180 - (s.mode === "PLAN" ? 0 : s.hdg)) * Math.PI / 180);
            c.strokeStyle = C.green; c.lineWidth = 3; c.beginPath(); c.moveTo(0, 17); c.lineTo(0, -15); c.moveTo(-7, -5); c.lineTo(0, -16); c.lineTo(7, -5); c.stroke(); c.restore();
        }
        if (a) {
            write(a.icao + (a.iata ? "  " + a.iata : ""), w - 14, 32, 25, C.ink, "right");
            if (a.name) {
                c.font = "16px " + FONT;
                write(a.name, w - 14, 56, Math.max(10, Math.min(16, 16 * w * 0.48 / c.measureText(a.name).width)), C.ink, "right");
            }
        }
        if (here) {
            var text = here.kind + " " + String(here.id).replace(/\./g, "/"), y = h - 26;
            var hereColour = here.kind === "RWY" ? C.ink : here.colour === "blue" ? C.lineBlue : here.colour === "orange" ? C.lineOrange : C.twyText;
            c.font = "27px " + FONT; var bw = c.measureText(text).width + 30;
            c.fillStyle = "#000000"; c.fillRect(w / 2 - bw / 2, y - 29, bw, 40);
            c.strokeStyle = hereColour; c.lineWidth = 2; c.strokeRect(w / 2 - bw / 2, y - 29, bw, 40);
            c.fillStyle = hereColour; c.textAlign = "center"; c.textBaseline = "alphabetic"; c.fillText(text, w / 2, y);
        }
        if (s.message) { write(s.message, w / 2, h * 0.3, 25, C.amber, "center"); }
    };

    root.AmdbOans = { Airport: Airport, OansMap: OansMap, LAYERS: LAYERS, NM: NM };
})(window);
