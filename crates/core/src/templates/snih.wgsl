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

// Vločka v buňce prostoru; povrch objektu ji jen protíná, takže se při
// otáčení nic neroztáhne.
fn vlocky(q: vec3<f32>, velikost: f32) -> f32 {
    let bunka = floor(q);
    let nahoda = hash(bunka - floor(bunka / 1024.0) * 1024.0 + vec3<f32>(3.0));
    let stred = 0.5 + (nahoda - 0.5) * 0.35;
    let polomer = velikost * 0.3 * (0.7 + 0.4 * nahoda.x);
    return 1.0 - smoothstep(polomer * 0.6, polomer, length(fract(q) - stred));
}

fn shade(s: Surface, p: Params) -> vec3<f32> {
    // Sněží v prostoru shora dolů.
    var q = s.world * p.density;
    q.x += 0.15 * sin(q.y * 1.7 + q.z);
    let pad = vec3<f32>(0.0, s.phase * 2.0, 0.0);
    let prvni = vlocky(q + pad, p.width);
    let druha = vlocky(q + pad + vec3<f32>(0.5, 0.33, 0.5), p.width);
    let treti = vlocky(q + pad + vec3<f32>(0.25, 0.66, 0.25), p.width);
    let ctvrta = vlocky(q + pad + vec3<f32>(0.75, 0.15, 0.75), p.width);
    let jemne = max(
        vlocky(q * 2.0 + pad * 2.0, p.width),
        vlocky(q * 2.0 + pad * 2.0 + vec3<f32>(0.5, 0.33, 0.5), p.width),
    );
    let velke = max(max(prvni, druha), max(treti, ctvrta));
    var barva = mix(p.pozadi, p.vzor, max(velke, jemne * 0.55));
    // Čepice sněhu leží vždy nahoře.
    let vyska = dot(s.local, s.up);
    let okraj = 0.33 + (sum3(s.local * 9.0) - 0.5) * 0.22;
    let cepice = smoothstep(okraj, okraj + 0.03, vyska);
    return mix(barva, p.vzor * (0.85 + 0.15 * sum3(s.local * 40.0)), cepice);
}
