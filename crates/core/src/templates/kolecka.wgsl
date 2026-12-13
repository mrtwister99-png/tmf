// Vlastní kopie vestavěných Koleček.
//! param speed "Rychlost" 0 3 0.5
//! param density "Hustota" 0.5 8 4
//! param width "Šířka kruhu" 0.05 0.95 0.35
//! color vzor "Barva kruhu" #1eaaff
//! color pozadi "Pozadí" #0a1e5a

fn shade(s: Surface, p: Params) -> vec3<f32> {
    // VZOR: s.radius je vzdálenost od středu stěny (přes sestavu od středu
    // sestavy). POHYB: kruhy se šíří ven.
    let poloha = s.radius * p.density - s.phase;
    // BARVA
    return mix(p.pozadi, p.vzor, band(poloha, p.width));
}
