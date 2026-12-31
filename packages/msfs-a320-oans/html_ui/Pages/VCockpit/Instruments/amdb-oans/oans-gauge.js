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
        var set = this.setting(), on = !!set;
        if (on !== this.shown) { this.shown = on; this.nd.style.display = on ? "block" : "none"; }
        if (!on) { return; }
        var lat = this.num("PLANE LATITUDE", "degree latitude"), lon = this.num("PLANE LONGITUDE", "degree longitude");
        if (now - this.lastLook > 10000) { this.lastLook = now; this.look(lat, lon); }
        this.map.draw({
            lat: lat, lon: lon, hdg: this.num("PLANE HEADING DEGREES TRUE", "degree"), gs: this.num("GROUND VELOCITY", "knots"),
            tas: this.num("AIRSPEED TRUE", "knots"), windDir: this.num("AMBIENT WIND DIRECTION", "degree"), windSpeed: this.num("AMBIENT WIND VELOCITY", "knots"),
            mode: set.mode, range: set.range, message: this.message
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
                self.colours(airport, get);

            });
        }).catch(function (e) {
            self.message = self.map.airport ? "" : "START FX OANS";
            console.warn("[fx-oans] " + e);
        }).then(function () { self.busy = false; });
    }

    /** The map is shown without waiting for these; a server too busy is asked again. */
    colours(airport, get, again) {
        var self = this;
        get(airport.icao + "/colourlines").then(function (fc) {
            airport.addColours(fc);
            if (self.map.airport === airport) { self.map.drawn = null; }
        }).catch(function (e) {
            console.warn("[fx-oans] blue and orange lines: " + e);
            if ((again || 0) < 3) { setTimeout(function () { if (self.map.airport === airport) { self.colours(airport, get, (again || 0) + 1); } }, 60000); }
        });
    }
}
