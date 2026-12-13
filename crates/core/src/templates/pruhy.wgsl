// Vlastní kopie vestavěných Pruhů.
//! param speed "Rychlost" 0 3 0.4
//! param density "Hustota" 0.25 6 1.2
//! param width "Šířka pruhu" 0.05 0.95 0.4
//! color vzor "Barva pruhu" #1eaaff
//! color pozadi "Pozadí" #0c0e28

fn shade(s: Surface, p: Params) -> vec3<f32> {
    // VZOR: směr, podle kterého se pruhy střídají.
    let smer = vec3<f32>(0.6154575, 0.492366, -0.6154575);
    // POHYB
    let poloha = dot(s.pos, smer) * p.density - s.phase;
    // BARVA
    return mix(p.pozadi, p.vzor, band(poloha, p.width));
}
