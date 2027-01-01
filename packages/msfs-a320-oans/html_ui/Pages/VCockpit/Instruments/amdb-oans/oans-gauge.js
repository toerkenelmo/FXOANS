// What every aircraft's gauge has in common: position, airport and drawing. An aircraft's own
// file says where its ND is, whether the map is on, and at which range and mode.
var AMDB_OANS_BASE = "http://127.0.0.1:8770/v1/";

class AmdbOansGauge extends BaseInstrument {
    /** Lay the map over the ND: x, y, width and height in the gauge. */
    place(x, y, w, h) {
        this.nd = document.getElementById("AmdbOansMap");
        this.map = new AmdbOans.OansMap(this.nd);
        this.nd.style.left = x + "px"; this.nd.style.top = y + "px";
        this.nd.style.width = w + "px"; this.nd.style.height = h + "px";
        this.map.resize(w, h);
        this.shown = false; this.lastDraw = 0; this.lastLook = 0; this.message = "";
        this.tell("loaded");
    }

    /** Which display this is, for the program's log. */
    who() { return "?"; }

    /** Say something in the FX OANS log: that the display is there, what it shows, what failed.
     *  Each thing once, so a fault in every frame is one line. */
    tell(what) {
        this.told = this.told || {};
        if (this.told[what]) { return; }
        this.told[what] = true;
        var self = this;
        fetch(AMDB_OANS_BASE + "gauge?who=" + encodeURIComponent(this.who()) + "&says=" + encodeURIComponent(String(what).slice(0, 300)))
            // The program may be started later; say it again then.
            .catch(function () { setTimeout(function () { self.told[what] = false; }, 15000); });
    }

    num(name, unit) { return Number(SimVar.GetSimVarValue(name, unit || "number")) || 0; }

    /** Whether the map shows, and how: { mode: "PLAN"|"ARC"|"NAV", range: NM }, or null for off. */
    setting() { return null; }

    Update() {
        super.Update();
        if (!this.map) { return; }
        var now = Date.now();
        if (now - this.lastDraw < 100) { return; }
        this.lastDraw = now;
        try { this.show(now); } catch (e) { this.tell("ERROR " + (e && e.stack || e)); }
        this.tell("loaded");
    }

    show(now) {
        var set = this.setting(), on = !!set;
        if (on !== this.shown) { this.shown = on; this.nd.style.display = on ? "block" : "none"; }
        var lat = this.num("PLANE LATITUDE", "degree latitude"), lon = this.num("PLANE LONGITUDE", "degree longitude");
        // Looked for with the map off as well, on the ground: it is there when it is wanted.
        if ((on || this.num("SIM ON GROUND", "bool")) && now - this.lastLook > 10000) { this.lastLook = now; this.look(lat, lon); }
        if (!on) { return; }
        this.tell("map on, " + set.mode + " " + set.range + " NM");
        this.map.draw({
            lat: lat, lon: lon, hdg: this.num("PLANE HEADING DEGREES TRUE", "degree"),
            mode: set.mode, range: set.range, message: this.message,
            gs: this.num("GROUND VELOCITY", "knots"), tas: this.num("AIRSPEED TRUE", "knots"),
            windDir: this.num("AMBIENT WIND DIRECTION", "degrees"), windSpd: this.num("AMBIENT WIND VELOCITY", "knots")
        });
    }

    /** Find the nearest airport and load it when it is another than the one shown. */
    look(lat, lon) {
        if (this.busy || (Math.abs(lat) < 0.02 && Math.abs(lon) < 0.02)) { return; }
        this.busy = true;
        var self = this, get = function (path) { return fetch(AMDB_OANS_BASE + path).then(function (r) { if (!r.ok) { throw new Error("HTTP " + r.status); } return r.json(); }); };
        get("nearest?lat=" + lat.toFixed(4) + "&lon=" + lon.toFixed(4) + "&radius_km=37&limit=1").then(function (rows) {
            var icao = rows[0] && rows[0].idarpt;
            if (!icao) { self.map.setAirport(null); self.message = "NO AIRPORT IN RANGE"; return null; }
            if (self.map.airport && self.map.airport.icao === icao) { self.message = ""; return null; }
            self.message = "LOADING " + icao;
            return get(icao + "?projection=EPSG%3A4326&include=" + AmdbOans.LAYERS.join(",")).then(function (body) {
                var airport = new AmdbOans.Airport(icao, body);
                self.map.setAirport(airport); self.message = "";
                self.present(airport, get);
            });
        }).catch(function (e) {
            self.message = self.map.airport ? "" : "START FX OANS";
            console.warn("[fx-oans] " + e);
            if (!/fetch|network|Type error/i.test(String(e))) { self.tell("ERROR " + e); }
        }).then(function () { self.busy = false; });
    }

    /** OpenStreetMap's present state, laid over the map when it comes; the map does not wait
     *  for it. A server too busy is asked again. */
    present(airport, get, again) {
        var self = this;
        get(airport.icao + "/live").then(function (live) {
            airport.update(live);
            if (self.map.airport === airport) { self.map.drawn = null; }
        }).catch(function (e) {
            console.warn("[fx-oans] OpenStreetMap: " + e);
            if ((again || 0) < 5) { setTimeout(function () { if (self.map.airport === airport) { self.present(airport, get, (again || 0) + 1); } }, 30000); }
        });
    }
}
