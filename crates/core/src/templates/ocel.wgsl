// Ocel: broušený kov s odlesky, pevný materiál.
//! param speed "Pohyb odlesku" 0 1 0.08
//! param density "Jemnost broušení" 1 8 3
//! param width "Lesk" 0.05 0.95 0.55
//! color vzor "Barva kovu" #c3ccd6
//! color pozadi "Barva stínu" #2b3138

fn zrno(bunka: vec2<f32>) -> f32 {
    let b = bunka - floor(bunka / 1024.0) * 1024.0;
    return hash(vec3<f32>(b, 3.0)).x;
}

fn sum2(q: vec2<f32>) -> f32 {
    let i = floor(q);
    let f = fract(q);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(zrno(i), zrno(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(zrno(i + vec2<f32>(0.0, 1.0)), zrno(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

fn vrstva(q: vec2<f32>) -> f32 {
    // Vrstva jemnější než pixel by jen blikala, proto se ztratí do průměru.
    let ostrost = clamp(1.5 - max(fwidth(q.x), fwidth(q.y)), 0.0, 1.0);
    return mix(0.5, sum2(q), ostrost);
}

fn shade(s: Surface, p: Params) -> vec3<f32> {
    var rovina = s.pos.xy;
    if s.face == 0 || s.face == 1 {
        rovina = s.pos.zy;
    }
    if s.face == 2 || s.face == 3 {
        rovina = s.pos.xz;
    }
    // Vlákna broušení: dlouhá vodorovně, hustá svisle.
    let q = rovina * vec2<f32>(p.density, p.density * 30.0);
    let vlakna = vrstva(q) * 0.6 + vrstva(q * vec2<f32>(2.3, 2.7)) * 0.4 - 0.5;
    // Světlo shora zepředu: stěny se liší, takže tvar drží.
    let n = normalize(cross(dpdy(s.world), dpdx(s.world)));
    let svetlo = clamp(dot(n, normalize(vec3<f32>(0.35, 0.75, 0.55))), 0.0, 1.0);
    // Široké pruhy odrazu, které pomalu putují.
    let poloha = dot(rovina, vec2<f32>(0.55, 0.8)) - s.phase + vlakna * 0.08;
    let odraz = 0.5 + 0.5 * cos(6.2831853 * poloha);
    let lesk = pow(odraz, 8.0) * p.width + pow(0.5 + 0.5 * cos(12.566371 * poloha + 2.0), 3.0) * p.width * 0.25;
    var barva = mix(p.pozadi, p.vzor, clamp(0.2 + 0.55 * svetlo + 0.25 * odraz, 0.0, 1.0));
    barva *= 1.0 + vlakna * 0.45;
    return barva + (p.vzor * 0.5 + vec3<f32>(0.5)) * lesk * (0.8 + vlakna);
}
