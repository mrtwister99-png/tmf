// Vlastní kopie vestavěných Bublin.
//! param speed "Rychlost" 0 3 0.5
//! param density "Hustota" 1 8 3
//! param width "Velikost bubliny" 0.1 0.95 0.7
//! color vzor "Barva bubliny" #78dcff
//! color pozadi "Pozadí" #0a1e5a

fn shade(s: Surface, p: Params) -> vec3<f32> {
    // Rozvinutí povrchu do roviny.
    var rovina = vec2<f32>(s.pos.x - s.pos.z, s.pos.y);
    if s.face == 2 || s.face == 3 {
        rovina = s.pos.xz;
    }
    let footprint = length(fwidth(s.pos)) * p.density;

    // POHYB: celé pole buněk stoupá.
    let q = rovina * p.density + vec2<f32>(0.37, 0.19 - s.phase);
    var bunka = floor(q);
    bunka.y -= floor(bunka.y / 1024.0) * 1024.0;
    let nahoda = hash(vec3<f32>(bunka, 7.0));

    // VZOR: jedna bublina v buňce.
    let polomer = p.width * 0.5 * (0.65 + 0.35 * nahoda.x);
    let stred = (nahoda.yz - 0.5) * 2.0 * (0.5 - polomer);
    let vzdalenost = length(fract(q) - 0.5 - stred);
    let hrana = max(footprint, 0.00001);
    let kotouc = clamp((polomer - vzdalenost) / hrana + 0.5, 0.0, 1.0);
    let vnitrek = clamp((polomer * 0.72 - vzdalenost) / hrana + 0.5, 0.0, 1.0);

    // BARVA
    return mix(p.pozadi, p.vzor, kotouc - vnitrek * 0.65);
}
