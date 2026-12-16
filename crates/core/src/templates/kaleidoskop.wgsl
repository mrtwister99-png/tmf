// Kaleidoskop: do sebe vnořené mnohoúhelníky, které se točí a vtahují dovnitř.
//! param speed "Rychlost" 0 3 0.4
//! param density "Počet cípů" 3 12 6
//! param width "Šířka prstenců" 0.05 0.95 0.5
//! color vzor "Barva vzoru" #ff2bd6
//! color pozadi "Pozadí" #07021a

fn duha(t: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.2831853 * (vec3<f32>(t) + vec3<f32>(0.0, 0.33, 0.67)));
}

fn shade(s: Surface, p: Params) -> vec3<f32> {
    let bod = s.uv - 0.5;
    let r = max(length(bod), 0.0005);
    let cipy = floor(p.density + 0.5);
    let dilek = 6.2831853 / cipy;
    // Prstence v logaritmu vzdálenosti: stejný tvar se opakuje do nekonečna.
    let hloubka = log2(r) * 3.0;
    // Každá hloubka je pootočená, takže vzniká zkroucený tunel.
    let uhel = atan2(bod.y, bod.x) + 0.45 * sin(hloubka * 1.3 + s.phase * 2.0) + s.phase * 0.5;
    // Zrcadlový přehyb úhlu dává rovné strany i souměrnost.
    let a = abs(uhel - dilek * floor(uhel / dilek + 0.5));
    let hrana = log2(r * cos(a)) * 3.0 + s.phase * 2.0;
    let paprsek = a / dilek * 2.0;
    // Jemnost v pixelech; ve středu, kde by vzor jen šuměl, se rozplyne.
    let px = length(fwidth(bod)) / r * 4.5;
    let ostre = clamp(1.5 - px, 0.0, 1.0);
    let w = max(px, 0.001);
    let prsten = smoothstep(-w, w, p.width - fract(hrana));
    let klin = smoothstep(-w, w, 0.5 - abs(fract(paprsek * 1.5 - hrana * 0.5) - 0.5) * 2.0);
    // Šachovnice prstenců a klínů.
    let pole = prsten + klin - 2.0 * prsten * klin;
    let barvy = mix(p.vzor, duha(floor(hrana) * 0.17 + paprsek * 0.2 - s.phase * 0.25), 0.6);
    var barva = mix(p.pozadi, barvy, pole);
    // Tenké bílé linky na rozhraní prstenců.
    let linka = 1.0 - smoothstep(0.03, 0.03 + w * 2.0, abs(fract(hrana + 0.5) - 0.5));
    barva = mix(barva, vec3<f32>(1.0), linka * 0.8);
    return mix(mix(p.pozadi, p.vzor, 0.5), barva, ostre);
}
