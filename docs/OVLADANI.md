# Ovládání

## Okno

| Část | Obsah |
|---|---|
| Horní lišta | Nový, Otevřít…, Uložit, Uložit jako…, přepínač režimu, název souboru a zprávy |
| Vlevo | seznam objektů a pod ním vlastnosti vybrané kostky |
| Uprostřed | **Pracovní pohled** (mřížka, obrys výběru, jehlan projektoru) |
| Vedle něj | **Projekční výstup** – jen to, co by vysílal projektor |
| Vpravo | nastavení virtuálního projektoru |
| Dole | časová osa (jen v režimu Animace) |

Vlastnosti mají u každé osy posuvník i číselné pole. Posuvník má omezený rozsah (posun ±5 m, rotace ±180°, měřítko 0,1–4); přesnější nebo větší hodnotu napište do pole. Řádek **Vše** u měřítka nastaví všechny tři osy najednou.

Číselná pole: klikněte, napište hodnotu a potvrďte Enterem (nebo klikněte jinam), případně hodnotu měňte tažením myší do stran. Desetinný oddělovač je tečka nebo čárka.

## Více objektů a skupiny

**Označení:** zaškrtněte políčka v seznamu, nebo klikejte na názvy či kostky v pracovním pohledu s `Ctrl` (nebo `Shift`). Klik bez klávesy označí jen jeden objekt.

**Skupina:** označte aspoň dva objekty a stiskněte **Vytvořit skupinu z označených** (`Ctrl+G`). Klik na řádek **Skupina: …** označí všechny její členy. Ve vlastnostech lze skupinu přejmenovat nebo tlačítkem **Rozdělit** zrušit (objekty zůstanou). Objekt je nejvýše v jedné skupině; při zařazení do nové se z původní vyjme. Kliknutí na člena skupiny upravuje jen jeho.

**Společná úprava** (jakmile je označeno víc objektů, i bez uložené skupiny):

| Ovládání | Význam |
|---|---|
| Velikost – změna [%] | každá kostka se změní o procento **své vlastní** velikosti: `100` = dvojnásobek, `-50` = polovina. Kostky 0,5 a 2 se po `100` změní na 1 a 4. |
| Posunout všechny o [m] | stejný posun pro všechny, vzájemné polohy zůstanou |
| Otočit každou o [°] | každá se otočí kolem vlastního středu |

Hodnoty se počítají od stavu, ve kterém jste začali: tažením zpět na `0` se vše vrátí. Po změně času, režimu nebo po úpravě některé kostky zvlášť začínají znovu od nuly. Při zvětšování se středy nehýbou, takže se kostky mohou začít prolínat. V režimu **Animace** dostane klíč každá označená kostka; **+ Vložit klíč** a **Smazat klíč** platí také pro všechny označené.

## Rozmístění a animace

- **Rozmístění** mění *základní polohu* – místo, kde stojí skutečná krabice. Animace se v tomto režimu nezobrazuje.
- **Animace** mění *pózu vůči základu*. Posun 0, rotace 0 a měřítko 1 znamenají „beze změny“. Posun je v osách scény (X doprava, Y nahoru, Z k divákovi), rotace v osách kostky. Klíče základní polohu nikdy nepřepíšou.

**V režimu Animace se každá změna hned uloží do klíče v aktuálním čase.** Když kostka ještě žádný klíč nemá a vy ji upravíte v jiném čase než 0, doplní se automaticky i klíč v 0 s se základní pózou, takže je rovnou odkud animovat. Zpět (undo) není; nechtěný klíč smažte tlačítkem **Smazat klíč**.

## Od spuštění k první vlastní animaci

1. Spusťte `cargo run`. Uvidíte čtyři kostky.
2. V režimu **Rozmístění** klikněte na horní pravou kostku. Vpravo nastavte `Pozice Z` na `-0.4` (dozadu) a `Rotace Y` na `20`.
3. Nahoře přepněte na **Animace**. Dole nastavte **Délka klipu** na `4`.
4. Do pole **Čas** zadejte `2` (nebo klikněte na osu). Vlevo nastavte `Posun X` na `0.8` a `Rotace Y` na `45`. Klíče v 0 s a 2 s vzniknou samy.
5. **Čas** `4`: vraťte `Posun X` na `0` a `Rotace Y` na `0`.
6. Zaškrtněte **Smyčka** a stiskněte **▶ Přehrát**.

**Nejdřív nastavte čas, potom upravte kostku.**

Zvětšování: v čase `5` posuňte **Měřítko – Vše** na `2` a přehrajte; kostka se z původní velikosti plynule zvětší.

## Časová osa

- Klik nebo tažení po ose nastaví čas (po 0,01 s; v blízkosti klíče vybrané kostky se přichytí na klíč).
- Pole **Čas** přijímá přesnou hodnotu s rozlišením 1 ms.
- Žluté kosočtverce jsou klíče označených kostek; pod osou jsou i jako tlačítka s časem.
- **+ Vložit klíč** zapíše právě zobrazenou pózu i beze změny (hodí se, když má kostka chvíli stát). **Nahradit klíč** se zobrazí, když v aktuálním čase klíč už je. **Smazat klíč** ho odstraní.
- **◀ Předchozí / Další ▶** skáčou po klíčích.
- **Náhled animace** vypnutý = obě kamery ukazují čisté rozmístění a pózu nelze upravovat. Přehrávání náhled zase zapne.
- Bez smyčky se přehrávání zastaví na konci; další Přehrát začne od začátku.
- Před prvním a po posledním klíči kostka drží krajní pózu. Aby smyčka neskákala, dejte stejnou pózu na začátek i konec klipu.
- Klip nelze zkrátit, pokud by tím vypadl nějaký klíč – aplikace napíše který.

## Kamery

Pracovní pohled:

| Akce | Ovládání |
|---|---|
| Výběr kostky | klik levým (s `Ctrl` přidá/odebere; klik do prázdna výběr zruší) |
| Oblet | tažení levým |
| Posun | tažení pravým nebo středním |
| Přiblížení | kolečko |
| Výchozí pohled | `F` nebo tlačítko vlevo |

Virtuální projektor se pracovní kamerou **nemění**. Nastavuje se čísly vpravo: pozice v metrech, rotace ve stupních (X sklon, Y otočení, Z náklon) a svislý zorný úhel. Pracovní kamera se neukládá do projektu.

### Vstup do kamery projektoru

Tlačítko **Vstoupit do kamery** vpravo nahoře zobrazí obraz projektoru přes celou střední část a umožní ho řídit jako postavu ve hře:

| Akce | Ovládání |
|---|---|
| Vpřed / vzad | šipka nahoru / dolů, `W` / `S`; vpřed i obě tlačítka myši |
| Otáčení | šipka vlevo / vpravo, `A` / `D` |
| Úkrok | `Q` / `E` |
| Výš / níž | `PageUp` / `PageDown` |
| Rychleji | držet `Shift` |
| Rozhlížení | tažení levým nebo pravým tlačítkem po obrazu |
| Odejít | `Esc` nebo **Opustit kameru** |

Pohyb vpřed je vodorovný i při pohledu nahoru či dolů. Změny se ukládají do projektu (poloha projektoru není animovaná). **Výchozí poloha projektoru** vrátí tovární nastavení.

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
| `Ctrl+G` | skupina z označených |
| `F` | výchozí pracovní pohled |
| `Esc` | opustit kameru projektoru |

Zkratky neplatí, když píšete do pole. Funkce Zpět (undo) zatím není.
