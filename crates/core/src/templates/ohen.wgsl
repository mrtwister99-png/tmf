// Oheň: plameny šlehají odspodu každého objektu.
//! param speed "Rychlost" 0 4 1.4
//! param density "Jemnost plamenů" 1 8 3.5
//! param width "Výška plamenů" 0.05 0.95 0.6
//! color vzor "Barva ohně" #ff5500
//! color pozadi "Pozadí" #080204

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
    // Plameny jsou protažené nahoru a stoupají.
    let q = s.world * p.density * vec3<f32>(1.0, 0.55, 1.0);
    let nahoru = vec3<f32>(0.0, -s.phase, 0.0);
    let n = sum3(q + nahoru) * 0.6 + sum3(q * 2.0 + nahoru * 2.0) * 0.3 + sum3(q * 4.0 + nahoru * 4.0) * 0.1;
    // Plameny vždy šlehají vzhůru, ať je objekt otočený jakkoli.
    let vyska = clamp(dot(s.local, s.up) + 0.5, 0.0, 1.0);
    let sila = clamp((n - 0.5) * 1.8 + 1.0 - vyska / max(p.width, 0.05) * 0.75, 0.0, 1.0);
    var barva = mix(p.pozadi, p.vzor * 0.45, smoothstep(0.15, 0.4, sila));
    barva = mix(barva, p.vzor, smoothstep(0.4, 0.65, sila));
    let jadro = p.vzor * 1.2 + vec3<f32>(0.2, 0.55, 0.08);
    return mix(barva, jadro, smoothstep(0.7, 1.0, sila));
}
