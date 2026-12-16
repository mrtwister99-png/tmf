
// --- Posuvníky doplněné dílnou ---
//! param velikost "Velikost vzoru" 0.25 4 1
//! param otoceni "Otočení (°)" -180 180 0
//! param posun_x "Posun do strany" -1 1 0
//! param posun_y "Posun nahoru" -1 1 0
//! param odstin "Odstín barev" 0 1 0
//! param sytost "Sytost" 0 2 1
//! param jas "Jas" 0 3 1

fn shade(s: Surface, p: Params) -> vec3<f32> {
    // Vzor: posunout, otočit a zvětšit souřadnice.
    let a = radians(p.otoceni);
    let turn = mat2x2<f32>(cos(a), sin(a), -sin(a), cos(a));
    let shift = vec2<f32>(p.posun_x, p.posun_y);
    var t = s;
    t.uv = turn * (s.uv - 0.5 - shift) / p.velikost + 0.5;
    t.pos = vec3<f32>(turn * (s.pos.xy - shift) / p.velikost, s.pos.z / p.velikost);
    t.local = vec3<f32>(turn * (s.local.xy - shift) / p.velikost, s.local.z / p.velikost);
    let color = shade_base(t, p);
    // Barvy: otočení odstínu kolem šedé osy, sytost a jas.
    let h = p.odstin * 6.2831853;
    let k = vec3<f32>(0.57735027);
    let hued = color * cos(h) + cross(k, color) * sin(h) + k * dot(k, color) * (1.0 - cos(h));
    let gray = vec3<f32>(dot(hued, vec3<f32>(0.2126, 0.7152, 0.0722)));
    return max(mix(gray, hued, p.sytost), vec3<f32>(0.0)) * p.jas;
}
