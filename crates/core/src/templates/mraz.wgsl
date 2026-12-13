// Mráz: námraza postupně zarůstá od hran a zase taje.
//! param speed "Rychlost mrznutí" 0 1 0.12
//! param density "Jemnost krystalů" 2 16 7
//! param width "Zamrznutí" 0.05 0.95 0.7
//! color vzor "Barva námrazy" #e8fbff
//! color pozadi "Barva ledu" #2a6fa8

fn zrno(bunka: vec3<f32>) -> f32 {
    return hash(bunka - floor(bunka / 1024.0) * 1024.0).x;
}

fn sum3(q: vec3<f32>) -> f32 {
    let i = floor(q);
    let f = fract(q);
    let u = f * f * (3.0 - 2.0 * f);
    let dole = mix(
        mix(zrno(i), zrno(i + vec3<f32>(1.0, 0.0, 0.0)), u.x),
        mix(zrno(i + vec3<f32>(0.0, 1.0, 0.0)), zrno(i + vec3<f32>(1.0, 1.0, 0.0)), u.x),
        u.y,
    );
    let nahore = mix(
        mix(zrno(i + vec3<f32>(0.0, 0.0, 1.0)), zrno(i + vec3<f32>(1.0, 0.0, 1.0)), u.x),
        mix(zrno(i + vec3<f32>(0.0, 1.0, 1.0)), zrno(i + vec3<f32>(1.0, 1.0, 1.0)), u.x),
        u.y,
    );
    return mix(dole, nahore, u.z);
}

fn shade(s: Surface, p: Params) -> vec3<f32> {
    let q = s.pos * p.density;
    let hruby = sum3(q);
    let jemny = sum3(q * 2.0);
    // Jehličky krystalů: ostré hřebeny šumu.
    let jehly = 1.0 - abs(sum3(q * 2.0 + vec3<f32>(hruby * 3.0)) * 2.0 - 1.0);
    let krystal = pow(jehly, 4.0);
    // Vzdálenost od hrany stěny (0 na hraně).
    let a = abs(s.local);
    let velka = max(a.x, max(a.y, a.z));
    let mala = min(a.x, min(a.y, a.z));
    let od_hrany = clamp((velka - (a.x + a.y + a.z - velka - mala)) * 2.0, 0.0, 1.0);
    // Mrzne a taje dokola; rychlost 0 drží stav podle „Zamrznutí“.
    let vlna = 0.5 - 0.5 * cos(6.2831853 * s.phase);
    let rust = mix(1.0, vlna, step(0.0001, p.speed)) * p.width * 1.6;
    let namraza = 1.0 - smoothstep(rust - 0.25, rust + 0.05, od_hrany + (hruby - 0.5) * 0.7);
    let led = p.pozadi * (0.75 + 0.5 * jemny) + p.vzor * krystal * 0.12;
    let bila = mix(p.pozadi, p.vzor, clamp(0.55 + krystal * 0.6 + (jemny - 0.5) * 0.5, 0.0, 1.0));
    let trpyt = step(0.985, zrno(floor(s.pos * 60.0))) * namraza;
    return mix(led, bila, namraza) + p.vzor * trpyt;
}
