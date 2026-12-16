// Matný: klidná pevná barva s měkkým stínováním, bez odlesků.
//! param speed "Obíhání světla" 0 1 0
//! param density "Jemnost zrna" 10 120 45
//! param width "Kontrast stínu" 0.05 0.95 0.55
//! color vzor "Barva" #b9b2a8
//! color pozadi "Barva stínu" #3a342f

fn shade(s: Surface, p: Params) -> vec3<f32> {
    let n = normalize(cross(dpdy(s.world), dpdx(s.world)));
    // Při rychlosti 0 stojí světlo vpředu vpravo nahoře.
    let a = 6.2831853 * s.phase + 0.6;
    let svetlo = clamp(dot(n, normalize(vec3<f32>(sin(a), 0.9, cos(a)))) * 0.5 + 0.5, 0.0, 1.0);
    let podil = mix(1.0, svetlo, p.width);
    // Velmi jemné zrno, aby plocha nepůsobila jako plast.
    let bunka = floor(s.pos * p.density);
    let zrnko = hash(bunka - floor(bunka / 1024.0) * 1024.0).x - 0.5;
    let ostrost = clamp(1.5 - length(fwidth(s.pos * p.density)), 0.0, 1.0);
    return mix(p.pozadi, p.vzor, podil) * (1.0 + zrnko * 0.09 * ostrost);
}
