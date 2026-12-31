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
        // Hand the ND back to the aircraft's own OANS: our map hides while L:FX_OANS_HIDE
        // (both NDs) or L:FX_OANS_HIDE_CAPT / _FO (one ND) is set, so a BTV exit can be
        // picked on the original map. Bind one to a button (MobiFlight, FSUIPC, WINWING).
        if (this.num("L:FX_OANS_HIDE") || this.num("L:FX_OANS_HIDE_" + this.lvar)) { return null; }
        // 0 to 6 are the ND's own ranges, 7 to 11 the five the knob calls ZOOM.
        var step = Math.round(this.num("L:INI_MAP_RANGE_" + this.lvar + "_SWITCH"));
        var mode = ["PLAN", "ARC", "NAV"][Math.round(this.num("L:INI_MAP_MODE_" + this.lvar + "_SWITCH"))];
        return step >= 7 && mode && this.powered() ? { mode: mode, range: [5, 2, 1, 0.5, 0.2][Math.min(step, 11) - 7] } : null;
    }

    /** The A380's cockpit does not go by EFIS_x_AVAIL as the A350's does; its essential bus will do. */
    powered() {
        return this.num("L:INI_EFIS_" + this.side + "_AVAIL") === 1 || (this.full && this.num("L:INI_ELEC_AC_ESS_BUS_IS_POWERED") === 1);
    }
}
registerInstrument("amdb-a350-oans", AmdbA350Oans);
