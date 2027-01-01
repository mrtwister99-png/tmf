# Formát projektu, verze 12

Projekt je čitelný JSON v UTF-8. Doporučená přípona je `.tms.json`. Skutečné příklady: [examples/m2-pruhy.tms.json](../examples/m2-pruhy.tms.json) (verze 3, ponechána pro kontrolu kompatibility) a [examples/ukazka.tms.json](../examples/ukazka.tms.json) (verze 2, ponechán pro kontrolu kompatibility). Automatický test ověřuje, že se oba načtou.

## Jednotky a osy

- Délky v metrech, úhly ve stupních, čas v sekundách, měřítko je bezrozměrný násobek.
- +X doprava, +Y nahoru, +Z k divákovi (pravotočivý systém).
- Rotace `[x, y, z]` = otočení kolem os X, Y, Z, skládané jako `Ry · Rx · Rz`.
- Kamera projektoru se při nulové rotaci dívá ve směru −Z.

## Struktura

```json
{
  "format": "tms-project",
  "version": 13,
  "clip": { "duration_s": 4.0, "loop": true },
  "projector": {
    "position": [3.2, 1.9, 5.0],
    "rotation_deg": [-8.5, 32.6, 0.0],
    "fov_y_deg": 32.0,
    "resolution": [1280, 720]
  },
  "objects": [
    {
      "id": "cube-top-right",
      "name": "Horní pravá",
      "shape": "cube",
      "base": { "position": [0.52, 1.5, 0.0], "rotation_deg": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0] },
      "keys": [
        { "time_s": 0.0, "offset": { "position": [0.0, 0.0, 0.0], "rotation_deg": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0] } }
      ]
    }
  ],
  "groups": [
    { "id": "group-1", "name": "Skupina 1", "members": ["cube-top-right"] }
  ],
  "materials": [
    {
      "id": "material-1",
      "name": "Modré pruhy",
      "effect": "stripes",
      "mapping": "assembly",
      "color": [30, 170, 255],
      "background": [12, 14, 40],
      "params": { "density": 1.2, "speed": 0.4, "width": 0.4 }
    }
  ]
}
```

Objekt může mít navíc `"material": "material-1"` a `"face_materials": { "front": "material-2" }`.

| Pole | Význam | Platné hodnoty |
|---|---|---|
| `format` | identifikace souboru | přesně `tms-project` |
| `version` | verze formátu | `5` (čtou se i `1` až `4`) |
| `clip.duration_s` | délka klipu | 0,1 až 3600 |
| `clip.loop` | přehrávat ve smyčce | `true` / `false` |
| `projector.position` | poloha virtuálního projektoru | −1000 až 1000 |
| `projector.rotation_deg` | natočení | −36000 až 36000 |
| `projector.fov_y_deg` | svislý zorný úhel | 5 až 150 |
| `projector.lens_shift` | nepovinný posun obrazu objektivem doprava a nahoru v polovinách rozměru obrazu | −3 až 3, výchozí `[0, 0]` |
| `projector.resolution` | rozlišení výstupu (určuje poměr stran) | 16 až 4096 v obou osách |
| `objects` | seznam objektů | 1 až 256 |
| `objects[].id` | stabilní identifikátor | neprázdný, jedinečný |
| `objects[].name` | zobrazovaný název | neprázdný |
| `objects[].shape` | tvar: krychle o hraně 1 m nebo koule o průměru 1 m | `cube`, `sphere` (koule nesmí mít `face_materials`) |
| `objects[].base` | základní (fyzická) poloha | pozice a rotace jako výše, měřítko 0,01 až 100 |
| `objects[].keys` | klíče animace | nejvýše 10 000 |
| `keys[].time_s` | čas klíče | 0 až `duration_s`, celé milisekundy, vzestupně bez opakování |
| `keys[].offset` | póza **relativní k `base`** | stejné rozsahy jako `base` |

| Pole skupin | Význam | Platné hodnoty |
|---|---|---|
| `groups` | skupiny objektů (nepovinné) | nejvýše 256 |
| `groups[].id` | identifikátor skupiny | neprázdný, jedinečný |
| `groups[].name` | název | neprázdný |
| `groups[].members` | ID členů | neprázdný seznam existujících objektů; objekt nejvýše v jedné skupině |

Skupina nemá vlastní transformaci. Společná úprava přepíše hodnoty jednotlivých objektů.

| Pole materiálů | Význam | Platné hodnoty |
|---|---|---|
| `materials` | varianty efektů (nepovinné) | nejvýše 256 |
| `materials[].id` | stabilní identifikátor | neprázdný, jedinečný |
| `materials[].name` | název | neprázdný |
| `materials[].effect` | efekt | `stripes` |
| `materials[].mapping` | ukotvení vzoru | `object`, `assembly` |
| `materials[].color`, `background` | barva pruhu a pozadí, sRGB | tři celá čísla 0–255 |
| `materials[].params.speed` | rychlost v periodách za sekundu | 0 až 3 |
| `materials[].params.density` | pruhů na metr podél směru pruhů | 0,25 až 6 |
| `materials[].params.width` | šířka pruhu jako podíl periody | 0,05 až 0,95 |
| `objects[].material` | materiál celé kostky; bez něj bílá | ID existujícího materiálu |
| `objects[].face_materials` | přepsání stěn | klíče `front` (+Z), `back` (−Z), `right` (+X), `left` (−X), `top` (+Y), `bottom` (−Y) → ID materiálu |

Všechny tři parametry efektu jsou povinné, neznámý parametr se odmítne. Prázdné `material` a `face_materials` se do souboru nezapisují.

Neutrální `offset` je `position [0,0,0]`, `rotation_deg [0,0,0]`, `scale [1,1,1]`.

Skládání: `pozice = base + offset`, `rotace = base · offset`, `měřítko = base × offset` po složkách. Podrobnosti v [ARCHITEKTURA.md](ARCHITEKTURA.md).

## Efekty a pozice materiálu

`materials[].effect` je `stripes`, `bubbles`, `circles`, od verze 10 také `water`, `frost`, `snow`, `lava`, `fire`, `pixels` nebo `neon` (jejich rozsahy jsou v hlavičkách souborů `crates/core/src/templates/*.wgsl`). Parametry se u všech jmenují `speed`, `density`, `width`, rozsahy se liší:

| Efekt | `speed` | `density` | `width` |
|---|---|---|---|
| `stripes` | 0–3 | 0,25–6 | 0,05–0,95 |
| `bubbles` | 0–3 | 1–8 | 0,1–0,95 |
| `circles` | 0–3 | 0,5–8 | 0,05–0,95 |

| Pole | Význam | Platné hodnoty |
|---|---|---|
| `materials[].presets[]` | pozice materiálu (nepovinné): `slot`, `effect`, `mapping`, `color`, `background`, `params` | `slot` 1–9, jedinečný |
| `materials[].preset` | naposledy uložená nebo vyvolaná pozice (nepovinné) | obsazená pozice |
| `materials[].local` | místní kopie pro cíl hraní, `group:<id>` / `object:<id>` (nepovinné) | |
| `materials[].group` | přihrádka v seznamu materiálů (nepovinné) | existující `material_groups[].id` |
| `material_groups` | přihrádky pro třídění seznamu materiálů (nepovinné); na vzhled nemají vliv | nejvýše 64 |
| `material_groups[].id` | identifikátor přihrádky | neprázdný, jedinečný |
| `material_groups[].name` | název | neprázdný |

## Vlastní shadery (`shaders`)

Příklad: [examples/shaderova-dilna.tms.json](../examples/shaderova-dilna.tms.json).

| Pole | Význam | Platné hodnoty |
|---|---|---|
| `shaders[]` | `id`, `name`, `source` (celý zdrojový kód) | nejvýše 64; kód do 32 kB a musí projít překladem |
| `materials[].effect` | `custom` u vlastního shaderu | |
| `materials[].shader` | ID shaderu | existující; jen u `custom` |
| `materials[].params` | hodnoty číselných parametrů | přesně ty, které kód deklaruje, v jejich rozsahu |
| `materials[].colors` | hodnoty barev `[r, g, b]` | přesně ty, které kód deklaruje |

Pozice materiálu a materiály ve vzhledech nesou `shader` a `colors` stejně. Definice parametrů jsou součástí `source` (řádky `//!`).

## Naskenované modely (`meshes`)

Geometrie není v JSON. Každý model je soubor `.glb` vedle projektu, obvykle ve složce `meshes/`. Při přenosu projektu kopírujte i ji („Uložit jako“ to udělá samo).

| Pole | Význam | Platné hodnoty |
|---|---|---|
| `meshes` | modely (nepovinné) | nejvýše 256 |
| `meshes[].id` | ID modelu | neprázdné, jedinečné |
| `meshes[].name` | název | neprázdný |
| `meshes[].glb_path` | cesta od složky projektu | relativní, lomítka `/`, bez `..`, končí `.glb` |
| `meshes[].width_m`, `height_m`, `depth_m` | rozměry v metrech | nezáporné |
| `objects[].shape` = `mesh` | objekt se skenem | |
| `objects[].mesh` | ID modelu | právě u tvaru `mesh` |

Objekt se skenem nemá `face_materials`, materiál platí pro celý povrch a vzor drží na objektu (mapování `object`). `.glb` zapisuje a čte jen TMS: metry, pozice, normály, barvy vrcholů a indexy. Soubor smí mít nejvýše 64 MB.

## Vzhledy (`looks`)

Příklad: [examples/m3-cue.tms.json](../examples/m3-cue.tms.json).

| Pole | Význam | Platné hodnoty |
|---|---|---|
| `looks` | zachycené vzhledy (nepovinné) | nejvýše 9 |
| `looks[].slot` | pozice | 1–9, jedinečná |
| `looks[].name` | název | neprázdný |
| `looks[].materials` | kopie materiálů včetně tehdejších `params` | stejná pravidla jako `materials` |
| `looks[].surfaces[]` | `object`, volitelně `material` a `faces` | existující objekt; materiály z `looks[].materials`; `faces` jen stěny, které tvar má |

Prázdná pozice se nezapisuje. Vyvolaný vzhled se do souboru neukládá.

## Živé jízdy (`rides`)

| Pole | Význam | Platné hodnoty |
|---|---|---|
| `rides` | nahrané jízdy (nepovinné) | nejvýše 32, nejvýš jedna na cíl |
| `rides[].target` | cíl jízdy | `{"group": "…"}`, `{"object": "…"}` nebo `{"material": "…"}` |
| `rides[].length_s` | délka smyčky v sekundách | 0 až 600 |
| `rides[].moves[]` | zásahy s časem `time_s` a druhem `co` | nejvýše 4096, časy neklesající a do délky |

Druhy zásahů: `effect` (`effect`, volitelně `shader`), `number` (`key`, `value`), `color` (`key`, `value`) a `pattern` (`color`, `background`). Poloha ve smyčce ani to, zda zrovna hraje, se neukládá.

## Co se neukládá

Pracovní kamera, výběr, režim, aktuální čas, stav přehrávání, vypnutí náhledu, režim ovládání kamery projektoru, Monster mód, **dočasné živé hodnoty**, fáze efektů, rozbor hudby a běh nahraných jízd.

## Validace a chyby

Při otevření se soubor celý načte a zkontroluje; aktivní projekt se nahradí až po úspěchu. Odmítne se:

- neexistující nebo nečitelný soubor, soubor větší než 16 MB,
- neplatný JSON (zpráva obsahuje řádek a sloupec),
- chybějící nebo jiné `format`,
- chybějící, poškozený nebo příliš velký soubor modelu, neplatná cesta k němu,
- jiná `version` než 1 až 13, nenulový `lens_shift` ve verzi starší než 13, tvary `cylinder` až `pyramid3` ve verzi starší než 12, modely ve verzi starší než 11, efekty `water` až `neon` ve verzi starší než 10, `materials[].local` ve verzi starší než 8, vlastní shadery ve verzi starší než 7, shader, který neprojde překladem, bubliny, kolečka a pozice materiálu ve verzi starší než 6, vzhledy ve verzi starší než 5, koule ve verzi starší než 4,
- odkaz na neexistující materiál, neplatný parametr materiálu,
- chybějící **nebo neznámé** pole, špatný typ,
- hodnota mimo rozsah, duplicitní ID, klíč mimo klip, neseřazené nebo duplicitní klíče.

Technická část hlášky o syntaxi pochází z knihovny a je anglicky.

Ukládání probíhá přes dočasný soubor `<název>.tmp`, který se nakonec přejmenuje na cílový, takže přerušený zápis nepoškodí předchozí verzi. Stejnou validací prochází i data před uložením.

## Verze

- **1** – bez skupin a materiálů.
- **2** – přidává `groups`.
- **3** – přidává `materials`, `objects[].material` a `objects[].face_materials`.
- **4** – přidává tvar `sphere`.
- **5** – přidává `looks`. Starší projekt se otevře se všemi pozicemi prázdnými.
- **6** – přidává efekty `bubbles` a `circles` a `materials[].presets` / `preset`.
- **7** – přidává `shaders`, efekt `custom`, `materials[].shader` a `colors`.
- **8** – přidává `materials[].local`.
- **9** – úhly mezi klíči se počítají přesně podle čísel (dřív nejkratší cestou). Při otevření staršího souboru se úhly v klíčích přepíšou tak, aby animace vypadala stejně (180° → −90° na 180° → 270°).
- **10** – přidává efekty `water`, `frost`, `snow`, `lava`, `fire`, `pixels` a `neon`.
- **11** – přidává `meshes`, tvar `mesh` a `objects[].mesh`.
- **12** – přidává tvary `cylinder`, `cone`, `pyramid` a `pyramid3`. Všechny se v měřítku 1 vejdou do krychle 1 m se středem v počátku. `face_materials` smí mít jen stěny tvaru: válec `front` (plášť), `top`, `bottom`; kužel `front` (plášť), `bottom`; jehlan `front`, `right`, `back`, `left`, `bottom`; trojboký jehlan `front` (+Z), `right` (+X), `left` (−X), `bottom`.
- **13** – přidává `projector.lens_shift`.

Starší soubor se otevře s bílými kostkami a beze změny transformací, klíčů, skupin a projektoru. **Samotné otevření soubor na disku nemění**; verze 9 vznikne až uložením. Starší sestavení soubor verze 9 neotevře, proto si starý soubor nechte a uložte jako nový, pokud ho ještě chcete otevírat starší verzí. Novější formát musí opět zvýšit `version`.
