// Láva: tekoucí žhavé praskliny v tmavé krustě.
//! param speed "Rychlost" 0 2 0.25
//! param density "Hustota" 1 8 2.5
//! param width "Žhavost" 0.05 0.95 0.5
//! color vzor "Barva lávy" #ff5a00
//! color pozadi "Barva krusty" #2a0600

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
    let ohyb = vec3<f32>(
        sum3(q + vec3<f32>(0.0, s.phase, 0.0)),
        sum3(q + vec3<f32>(5.2, 1.3, s.phase)),
        sum3(q + vec3<f32>(s.phase, 9.1, 2.8)),
    );
    let r = q + ohyb * 1.8;
    let n = sum3(r) * 0.65 + sum3(r * 2.0 + vec3<f32>(0.0, -s.phase, 0.0)) * 0.35;
    // Žhavé jsou hřebeny šumu.
    let praskliny = 1.0 - abs(n * 2.0 - 1.0);
    let zar = pow(clamp(praskliny, 0.0, 1.0), mix(9.0, 1.5, p.width));
    let zrnko = sum3(q * 4.0);
    var barva = mix(p.pozadi * (0.4 + 1.2 * zrnko), p.vzor, smoothstep(0.05, 0.7, zar));
    // Nejžhavější místa jdou do žluta.
    let zluta = p.vzor * 1.5 + vec3<f32>(0.1, 0.35, 0.02);
    barva = mix(barva, zluta, smoothstep(0.7, 1.0, zar));
    return barva;
}
