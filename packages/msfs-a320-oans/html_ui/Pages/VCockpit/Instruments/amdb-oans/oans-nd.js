// The Fenix A320's NDs. The range knob's OANS positions are added to the cockpit by the FX OANS
// program and keep their place in one variable per side, as the H: events below do:
//   L:AMDB_OANS_ZOOM (captain), L:AMDB_OANS_ZOOM_FO: 0 = off, 1 to 5 = 5, 2, 1, 0.5, 0.2 NM.
//   H:AMDB_OANS_TOGGLE, _RANGE_DEC, _RANGE_INC; H:AMDB_OANS_FO_... for the first officer.
// On the ground the map is on by itself (0.5 NM) and cannot be switched off; the knob only
// changes the range. It turns off once the aircraft leaves the ground for take-off.
class AmdbFenixOans extends AmdbOansGauge {
    get templateID() { return "AmdbOansNd"; }
    get isInteractive() { return true; }

    connectedCallback() {
        super.connectedCallback();
        var fo = this.instrumentIndex === 2;
        this.zoomVar = "L:AMDB_OANS_ZOOM" + (fo ? "_FO" : "");
        this.modeVar = "L:S_FCU_EFIS" + (fo ? 2 : 1) + "_ND_MODE";
        this.events = fo ? "AMDB_OANS_FO_" : "AMDB_OANS_";
        this.fo = fo;
        this.taxi = false; this.byAuto = false;
        this.place(0, 0, 768, 768);
    }

    who() { return "Fenix " + (this.fo ? "F/O" : "CAPT"); }

    /** On the ground (and below taxi speed) the map is on by itself and cannot be switched off:
     *  a knob set to off is turned back on at 0.5 NM, the range is otherwise the knob's. Leaving
     *  the ground for take-off turns off a map that was only on because of this. */
    autoGround(zoom) {
        var gs = this.num("GROUND VELOCITY", "knots");
        var ground = !!this.num("SIM ON GROUND", "bool") && gs < (this.taxi ? 60 : 30);
        if (ground) {
            this.taxi = true;
            this.byAuto = true;
            if (zoom === 0) { zoom = 4; SimVar.SetSimVarValue(this.zoomVar, "number", 4); }
            return zoom;
        }
        if (this.taxi) {
            this.taxi = false;
            if (this.byAuto) { this.byAuto = false; SimVar.SetSimVarValue(this.zoomVar, "number", 0); return 0; }
        }
        return zoom;
    }

    onInteractionEvent(args) {
        super.onInteractionEvent(args);
        var name = String(args[0]), zoom = Math.round(this.num(this.zoomVar));
        if (name.indexOf(this.events) !== 0 || (!this.fo && name.indexOf("AMDB_OANS_FO_") === 0)) { return; }
        var to = { TOGGLE: zoom > 0 ? 0 : 4, RANGE_DEC: zoom > 0 ? Math.min(5, zoom + 1) : zoom, RANGE_INC: zoom > 1 ? zoom - 1 : zoom }[name.slice(this.events.length)];
        if (to !== undefined) { SimVar.SetSimVarValue(this.zoomVar, "number", to); }
    }

    setting() {
        // The page is as large as the display is drawn: twice its 768 layout pixels here.
        var k = Math.max(1, (window.innerWidth || 768) / 768);
        if (Math.abs(k - this.map.k) > 0.01) {
            this.map.resize(768, 768, k);
            this.nd.style.width = this.nd.style.height = 768 * k + "px";
        }
        var zoom = this.autoGround(Math.round(this.num(this.zoomVar)));
        var mode = { 2: "NAV", 3: "ARC", 4: "PLAN" }[Math.round(this.num(this.modeVar))];
        return zoom > 0 && mode ? { mode: mode, range: [5, 2, 1, 0.5, 0.2][Math.min(zoom, 5) - 1] } : null;
    }
}
registerInstrument("amdb-oans-nd-element", AmdbFenixOans);
