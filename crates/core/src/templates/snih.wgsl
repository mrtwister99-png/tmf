// Sníh: padající vločky a čepice sněhu nahoře.
//! param speed "Rychlost padání" 0 3 0.5
//! param density "Hustota vloček" 2 12 5
//! param width "Velikost vloček" 0.1 0.95 0.5
//! color vzor "Barva sněhu" #ffffff
//! color pozadi "Pozadí" #0b1736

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

fn vlocky(rovina: vec2<f32>, velikost: f32, posun: f32, sloupec: f32) -> f32 {
    // Lehké kývání do stran.
    let y = rovina.y + posun;
    let x = rovina.x + 0.18 * sin(y * 1.7 + sloupec);
    let q = vec2<f32>(x, y);
    var bunka = floor(q);
    bunka.y -= floor(bunka.y / 1024.0) * 1024.0;
    let nahoda = hash(vec3<f32>(bunka, sloupec));
    let polomer = velikost * 0.22 * (0.5 + nahoda.x);
    let stred = (nahoda.yz - 0.5) * (1.0 - 2.0 * min(polomer, 0.45));
    let vzdalenost = length(fract(q) - 0.5 - stred);
    return 1.0 - smoothstep(polomer * 0.4, polomer, vzdalenost);
}

fn shade(s: Surface, p: Params) -> vec3<f32> {
    var rovina = vec2<f32>(s.pos.x - s.pos.z, s.pos.y);
    if s.face == 2 || s.face == 3 {
        rovina = s.pos.xz;
    }
    let q = rovina * p.density;
    // Dvě vrstvy vloček; bližší padá dvakrát rychleji.
    let blizko = vlocky(q, p.width, s.phase * 2.0, 3.0);
    let daleko = vlocky(q * 2.0 + vec2<f32>(0.37, 0.11), p.width, s.phase * 2.0, 11.0);
    var barva = mix(p.pozadi, p.vzor, max(blizko, daleko * 0.55));
    // Čepice sněhu s nerovným okrajem.
    let okraj = 0.33 + (sum3(s.local * 9.0) - 0.5) * 0.22;
    let cepice = smoothstep(okraj, okraj + 0.03, s.local.y);
    return mix(barva, p.vzor * (0.85 + 0.15 * sum3(s.local * 40.0)), cepice);
}
