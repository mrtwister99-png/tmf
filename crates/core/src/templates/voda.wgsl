// Voda: vlnky a odlesky na hladině.
//! param speed "Rychlost" 0 3 0.6
//! param density "Hustota vln" 1 8 3
//! param width "Odlesky" 0.05 0.95 0.45
//! color vzor "Barva odlesků" #8fe9ff
//! color pozadi "Barva vody" #04306e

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
    // Dvě pole šumu jdou proti sobě; tam, kde se protnou, vznikne odlesk.
    let a = sum3(q + vec3<f32>(0.0, s.phase, 0.0));
    let b = sum3(q * 2.0 + vec3<f32>(s.phase, -s.phase, 0.0));
    let hrana = 1.0 - abs(a - b) * 2.5;
    let odlesk = pow(clamp(hrana, 0.0, 1.0), mix(12.0, 2.0, p.width));
    let hloubka = sum3(q * 0.5 + vec3<f32>(0.0, 0.0, s.phase));
    let voda = p.pozadi * (0.7 + 0.9 * hloubka);
    return mix(voda, p.vzor, odlesk);
}
