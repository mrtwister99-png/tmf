// Zvuk: ekvalizér, který jede podle hudby. Dole basy, uprostřed středy,
// nahoře výšky; na kick celá plocha zableskne. Bez hudby stojí tmavý.
//! param reaction "Reakce na hudbu" 0 2 1
//! param width "Šířka sloupců" 0.1 1 0.6
//! param glow "Záře kicku" 0 1 0.5
//! color vzor "Barva" #ff6a00
//! color pozadi "Pozadí" #05000a

fn shade(s: Surface, p: Params) -> vec3<f32> {
    let vyska = clamp(s.uv.y, 0.0, 1.0);
    // Tři vodorovné pásy, každý pro jedno pásmo.
    var sila = s.treb;
    if vyska < 0.3333 {
        sila = s.bass;
    } else if vyska < 0.6667 {
        sila = s.mid;
    }
    sila = clamp(sila * p.reaction, 0.0, 1.0);
    // Šestnáct sloupců na stěnu; naplní se zespoda podle hlasitosti pásma.
    let sloupec = fract(s.uv.x * 16.0);
    let tloustka = clamp(p.width, 0.05, 1.0) * 0.5;
    let stojka = step(0.5 - tloustka, sloupec) * step(sloupec, 0.5 + tloustka);
    let naplneno = step(fract(vyska * 3.0), sila);
    var barva = p.pozadi + p.vzor * stojka * naplneno;
    // Vrchní hrana sloupce svítí víc, ať je vidět, kam pásmo dosáhlo.
    let hrana = stojka * step(abs(fract(vyska * 3.0) - sila), 0.04);
    barva += (p.vzor + vec3<f32>(0.5)) * hrana * 0.8;
    // Záblesk na kick a pomalé dýchání v rytmu beatu.
    barva += p.vzor * s.kick * p.glow * 0.8;
    barva *= 0.75 + 0.25 * cos(6.2831853 * s.beat);
    return barva;
}
