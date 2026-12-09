# Ovládání

## Okno

| Část | Obsah |
|---|---|
| Horní lišta | Nový, Otevřít…, Uložit, Uložit jako…, přepínač režimu, název souboru a zprávy |
| Vlevo | seznam objektů, nastavení virtuálního projektoru |
| Uprostřed | **Pracovní pohled** (mřížka, obrys výběru, jehlan projektoru) |
| Vedle něj | **Projekční výstup** – jen to, co by vysílal projektor |
| Vpravo | vlastnosti vybrané kostky |
| Dole | časová osa (jen v režimu Animace) |

Číselná pole: klikněte, napište hodnotu a potvrďte Enterem (nebo klikněte jinam), případně hodnotu měňte tažením myší do stran. Desetinný oddělovač je tečka nebo čárka.

## Rozmístění a animace

- **Rozmístění** mění *základní polohu* – místo, kde stojí skutečná krabice. Animace se v tomto režimu nezobrazuje.
- **Animace** mění *pózu vůči základu*. Posun 0, rotace 0 a měřítko 1 znamenají „beze změny“. Posun je v osách scény (X doprava, Y nahoru, Z k divákovi), rotace v osách kostky. Klíče základní polohu nikdy nepřepíšou.

Upravená póza, kterou jste ještě nevložili jako klíč, je označená oranžovým upozorněním. **Změna času nebo spuštění přehrávání ji zahodí** a do souboru se neukládá.

## Od spuštění k první vlastní animaci

1. Spusťte `cargo run`. Uvidíte čtyři kostky.
2. V režimu **Rozmístění** klikněte na horní pravou kostku. Vpravo nastavte `Pozice Z` na `-0.4` (dozadu) a `Rotace Y` na `20`.
3. Nahoře přepněte na **Animace**. Dole nastavte **Délka klipu** na `4`.
4. V čase `0` stiskněte **+ Vložit klíč**.
5. Do pole **Čas** zadejte `2`. Vpravo nastavte `Posun X` na `0.8` a `Rotace Y` na `45`. Stiskněte **+ Vložit klíč**.
6. **Čas** `4`: vraťte `Posun X` na `0` a `Rotace Y` na `0`, znovu vložte klíč.
7. Zaškrtněte **Smyčka** a stiskněte **▶ Přehrát**.

**Nejdřív nastavte čas, potom upravte pózu, nakonec vložte klíč.**

## Časová osa

- Klik nebo tažení po ose nastaví čas (po 0,01 s; v blízkosti klíče vybrané kostky se přichytí na klíč).
- Pole **Čas** přijímá přesnou hodnotu s rozlišením 1 ms.
- Žluté kosočtverce jsou klíče vybrané kostky; pod osou jsou i jako tlačítka s časem.
- **Nahradit klíč** se zobrazí, když v aktuálním čase klíč už je. **Smazat klíč** ho odstraní.
- **◀ Předchozí / Další ▶** skáčou po klíčích.
- **Náhled animace** vypnutý = obě kamery ukazují čisté rozmístění a pózu nelze upravovat. Přehrávání náhled zase zapne.
- Bez smyčky se přehrávání zastaví na konci; další Přehrát začne od začátku.
- Před prvním a po posledním klíči kostka drží krajní pózu. Aby smyčka neskákala, dejte stejnou pózu na začátek i konec klipu.
- Klip nelze zkrátit, pokud by tím vypadl nějaký klíč – aplikace napíše který.

## Kamery

Pracovní pohled:

| Akce | Ovládání |
|---|---|
| Výběr kostky | klik levým (klik do prázdna výběr zruší) |
| Oblet | tažení levým |
| Posun | tažení pravým nebo středním |
| Přiblížení | kolečko |
| Výchozí pohled | `F` nebo tlačítko vlevo |

Virtuální projektor se pracovní kamerou **nemění**. Nastavuje se jen čísly vlevo: pozice v metrech, rotace ve stupních (X sklon, Y otočení, Z náklon) a svislý zorný úhel. Pracovní kamera se neukládá do projektu.

## Soubory

- **Uložit** zapíše do aktuálního souboru; u nového projektu se zeptá na místo.
- **Uložit jako…** vždy otevře dialog.
- **Otevřít…** nejdřív soubor celý zkontroluje. Když je vadný, zobrazí se červená zpráva a váš projekt zůstane.
- Při Nový, Otevřít nebo zavření okna s neuloženými změnami se aplikace zeptá.

## Klávesové zkratky

| Zkratka | Akce |
|---|---|
| `Ctrl+N` / `Ctrl+O` | Nový / Otevřít |
| `Ctrl+S` / `Ctrl+Shift+S` | Uložit / Uložit jako |
| `Mezerník` | přehrát / pauza (v režimu Animace) |
| `Home` | na začátek |
| `K` | vložit nebo nahradit klíč |
| `F` | výchozí pracovní pohled |

Zkratky neplatí, když píšete do pole. Funkce Zpět (undo) zatím není.
