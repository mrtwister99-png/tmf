# Formát projektu, verze 2

Projekt je čitelný JSON v UTF-8. Doporučená přípona je `.tms.json`. Skutečný příklad: [examples/ukazka.tms.json](../examples/ukazka.tms.json) (automatický test ověřuje, že se načte).

## Jednotky a osy

- Délky v metrech, úhly ve stupních, čas v sekundách, měřítko je bezrozměrný násobek.
- +X doprava, +Y nahoru, +Z k divákovi (pravotočivý systém).
- Rotace `[x, y, z]` = otočení kolem os X, Y, Z, skládané jako `Ry · Rx · Rz`.
- Kamera projektoru se při nulové rotaci dívá ve směru −Z.

## Struktura

```json
{
  "format": "tms-project",
  "version": 2,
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
  ]
}
```

| Pole | Význam | Platné hodnoty |
|---|---|---|
| `format` | identifikace souboru | přesně `tms-project` |
| `version` | verze formátu | `2` (čte se i `1`) |
| `clip.duration_s` | délka klipu | 0,1 až 3600 |
| `clip.loop` | přehrávat ve smyčce | `true` / `false` |
| `projector.position` | poloha virtuálního projektoru | −1000 až 1000 |
| `projector.rotation_deg` | natočení | −36000 až 36000 |
| `projector.fov_y_deg` | svislý zorný úhel | 5 až 150 |
| `projector.resolution` | rozlišení výstupu (určuje poměr stran) | 16 až 4096 v obou osách |
| `objects` | seznam objektů | 1 až 256 |
| `objects[].id` | stabilní identifikátor | neprázdný, jedinečný |
| `objects[].name` | zobrazovaný název | neprázdný |
| `objects[].shape` | tvar; krychle o hraně 1 m | `cube` |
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

Skupina nemá vlastní transformaci. Společná úprava přepíše hodnoty (nebo klíče) jednotlivých objektů.

Neutrální `offset` je `position [0,0,0]`, `rotation_deg [0,0,0]`, `scale [1,1,1]`.

Skládání: `pozice = base + offset`, `rotace = base · offset`, `měřítko = base × offset` po složkách. Podrobnosti v [ARCHITEKTURA.md](ARCHITEKTURA.md).

## Co se neukládá

Pracovní kamera, výběr, režim, aktuální čas, stav přehrávání, vypnutí náhledu a režim ovládání kamery projektoru.

## Validace a chyby

Při otevření se soubor celý načte a zkontroluje; aktivní projekt se nahradí až po úspěchu. Odmítne se:

- neexistující nebo nečitelný soubor, soubor větší než 16 MB,
- neplatný JSON (zpráva obsahuje řádek a sloupec),
- chybějící nebo jiné `format`,
- jiná `version` než 1 nebo 2,
- chybějící **nebo neznámé** pole, špatný typ,
- hodnota mimo rozsah, duplicitní ID, klíč mimo klip, neseřazené nebo duplicitní klíče.

Technická část hlášky o syntaxi pochází z knihovny a je anglicky.

Ukládání probíhá přes dočasný soubor `<název>.tmp`, který se nakonec přejmenuje na cílový, takže přerušený zápis nepoškodí předchozí verzi. Stejnou validací prochází i data před uložením.

## Verze

- **1** – první vydání, bez skupin. Aplikace takový soubor otevře a při uložení z něj udělá verzi 2. Samotné otevření soubor nemění.
- **2** – přidává `groups`.

Starší sestavení aplikace soubor verze 2 neotevře. Novější formát musí opět zvýšit `version`.
