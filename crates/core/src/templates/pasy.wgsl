// Ovládání: každý řádek „//!“ vytvoří posuvník nebo barvu.
//   //! param jméno "Popisek" minimum maximum výchozí
//   //! color jméno "Popisek" #rrggbb
//! param speed "Rychlost" 0 3 0.4
//! param rozestup "Rozestup pásů" 0.1 1 0.3
//! param sirka "Šířka pásu" 0.05 0.95 0.5
//! color pas "Barva pásu" #ff4628
//! color pozadi "Pozadí" #1e0606

// Vrací barvu jednoho bodu povrchu.
//   s.pos    poloha v metrech (x doprava, y nahoru, z k divákovi)
//   s.phase  nasčítaná rychlost, s.time  sekundy
fn shade(s: Surface, p: Params) -> vec3<f32> {
    // VZOR: s.pos.y dává vodorovné pásy.
    // Šikmé pásy: s.pos.y + s.pos.x - s.pos.z
    let pole = s.pos.y;

    // POHYB: odečtená fáze posouvá pásy.
    let poloha = pole / p.rozestup - s.phase;
    let pas = band(poloha, p.sirka);

    // BARVA
    return mix(p.pozadi, p.pas, pas);
}
