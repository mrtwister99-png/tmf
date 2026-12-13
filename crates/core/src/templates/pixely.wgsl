// Pixely: čtverečky, které se přelévají a blikají.
//! param speed "Rychlost blikání" 0 8 2
//! param density "Pixelů na metr" 2 32 8
//! param width "Podíl rozsvícených" 0.05 0.95 0.45
//! color vzor "Barva pixelů" #35ffa0
//! color pozadi "Pozadí" #06101c

fn jas(bunka: vec2<f32>, krok: f32, stena: i32) -> f32 {
    let k = krok - floor(krok / 1024.0) * 1024.0;
    return hash(vec3<f32>(bunka + vec2<f32>(f32(stena) * 17.0, 0.0), k)).x;
}

fn shade(s: Surface, p: Params) -> vec3<f32> {
    var rovina = s.pos.xy;
    if s.face == 0 || s.face == 1 {
        rovina = s.pos.zy;
    }
    if s.face == 2 || s.face == 3 {
        rovina = s.pos.xz;
    }
    let q = rovina * p.density;
    let bunka = floor(q);
    let krok = floor(s.phase);
    let n = mix(jas(bunka, krok, s.face), jas(bunka, krok + 1.0, s.face), smoothstep(0.6, 1.0, fract(s.phase)));
    let sviti = smoothstep(1.0 - p.width - 0.05, 1.0 - p.width + 0.05, n);
    let odstin = 0.45 + 0.75 * hash(vec3<f32>(bunka, 5.0)).y;
    // Tenká mezera mezi pixely.
    let f = abs(fract(q) - 0.5);
    let mezera = step(max(f.x, f.y), 0.45);
    return mix(p.pozadi, p.vzor * odstin, sviti) * (0.25 + 0.75 * mezera);
}
