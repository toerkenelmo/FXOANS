// The iniBuilds A350's and A380's NDs.
class AmdbA350Oans extends AmdbOansGauge {
    get templateID() { return "AmdbA350Oans"; }

    connectedCallback() {
        super.connectedCallback();
        var url = "";
        try { url = String(this.getAttribute("Url") || this.getAttribute("url") || ""); } catch (e) { /* the captain's A350 */ }
        this.side = /side=R/i.test(url) ? "R" : "L";
        this.lvar = this.side === "L" ? "CAPT" : "FO";
        // The A380 has a display for the ND (nd=full); on the A350 it is half of the inner one.
        this.full = /nd=full/i.test(url);
        if (this.full) { this.place(0, 0, 768, 1024); } else { this.place(this.side === "L" ? 819 : 0, 0, 819, 1024); }
    }

    who() { return (this.full ? "A380 " : "A350 ") + this.lvar; }

    setting() {
        // Our map hides while L:FX_OANS_HIDE (both NDs) or L:FX_OANS_HIDE_CAPT / _FO (one ND)
        // is set, so a BTV exit can be picked on the aircraft's own map. Bind one to a button
        // (MobiFlight, FSUIPC, WINWING).
        if (this.num("L:FX_OANS_HIDE") || this.num("L:FX_OANS_HIDE_" + this.lvar)) { return null; }
        // This aircraft shows its own OANS -- the one that wants a Navigraph subscription the FX
        // OANS map does not need -- in PLAN, so our map takes its place there. The ND mode knob
        // reads 0..4 (LS, VOR, NAV, ARC, PLAN); PLAN is 4. The range knob, 0..5, picks the zoom.
        if (Math.round(this.num("L:INI_MAP_MODE_" + this.lvar + "_SWITCH")) !== 4) { return null; }
        var r = Math.round(this.num("L:INI_MAP_RANGE_" + this.lvar + "_SWITCH"));
        return { mode: "PLAN", range: [0.5, 1, 2, 5, 10, 20][Math.min(Math.max(r, 0), 5)] || 0.5 };
    }

    /** The A380's cockpit does not go by EFIS_x_AVAIL as the A350's does; its essential bus will do. */
    powered() {
        return this.num("L:INI_EFIS_" + this.side + "_AVAIL") === 1 || (this.full && this.num("L:INI_ELEC_AC_ESS_BUS_IS_POWERED") === 1);
    }
}
registerInstrument("amdb-a350-oans", AmdbA350Oans);
