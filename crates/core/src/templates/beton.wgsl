// Beton: kámen se skvrnami a póry, pevný materiál.
//! param speed "Obíhání světla" 0 1 0
//! param density "Jemnost struktury" 1 10 3.5
//! param width "Póry" 0.05 0.95 0.45
//! color vzor "Barva betonu" #9a9891
//! color pozadi "Barva skvrn" #4b4a46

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
    let skvrny = sum3(q) * 0.55 + sum3(q * 2.7) * 0.3 + sum3(q * 7.0) * 0.15;
    let jemne = sum3(q * 18.0) - 0.5;
    var barva = mix(p.pozadi, p.vzor, smoothstep(0.2, 0.75, skvrny));
    barva *= 1.0 + jemne * 0.25;
    // Póry: drobné tmavé dírky.
    let dirka = smoothstep(1.0 - p.width * 0.35, 1.05 - p.width * 0.35, sum3(q * 11.0 + vec3<f32>(7.3)));
    barva *= 1.0 - dirka * 0.65;
    let n = normalize(cross(dpdy(s.world), dpdx(s.world)));
    let a = 6.2831853 * s.phase + 0.6;
    let svetlo = clamp(dot(n, normalize(vec3<f32>(sin(a), 0.9, cos(a)))) * 0.5 + 0.5, 0.0, 1.0);
    return barva * (0.45 + 0.75 * svetlo);
}
