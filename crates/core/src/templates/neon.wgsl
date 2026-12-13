// Neonové hrany: svítí jen hrany, zbytek je tma.
//! param speed "Rychlost pulzu" 0 3 0.5
//! param density "Záře" 0 1 0.45
//! param width "Tloušťka hran" 0.05 0.95 0.25
//! color vzor "Barva neonu" #00f0ff
//! color pozadi "Pozadí" #000000

fn shade(s: Surface, p: Params) -> vec3<f32> {
    // Hrana je tam, kde se dvě největší souřadnice vyrovnají. Na kouli tak
    // vzniknou stejné hrany jako na krychli, jen obtažené po povrchu.
    let a = abs(s.local);
    let velka = max(a.x, max(a.y, a.z));
    let mala = min(a.x, min(a.y, a.z));
    let d = velka - (a.x + a.y + a.z - velka - mala);
    let sirka = p.width * 0.08;
    let px = max(length(fwidth(s.local)), 0.00001);
    let cara = clamp((sirka - d) / px + 0.5, 0.0, 1.0);
    let dosah = sirka + 0.01 + p.density * 0.12;
    let zare = exp(-max(d - sirka, 0.0) / dosah * 3.0) * min(p.density * 2.0, 1.0);
    // Pulz běží po sestavě zdola nahoru.
    let vlna = 0.5 + 0.5 * sin(6.2831853 * (s.pos.y * 0.6 - s.phase));
    let pulz = mix(1.0, 0.55 + 0.7 * vlna, step(0.0001, p.speed));
    var barva = p.pozadi + p.vzor * max(cara, zare * 0.7) * pulz;
    // Horký střed trubice.
    let stred = clamp((sirka * 0.4 - d) / px + 0.5, 0.0, 1.0);
    barva = mix(barva, p.vzor + vec3<f32>(0.6), stred * pulz * 0.7);
    return barva;
}
