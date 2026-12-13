# Ovládání

## Okno

| Část | Obsah |
|---|---|
| Horní lišta | Nový, Otevřít…, Uložit, Uložit jako…, **Zpět**, **Znovu**, přepínač režimu, název souboru |
| Pod ní | záložky pohledů: **Pracovní pohled** (oranžová), **Projekční výstup** (žlutá), **Monster mód** (zelená) a řádek zpráv |
| Vlevo | tlačítka **+ Krychle**, **+ Koule**, **Duplikovat**, **Smazat**, seznam objektů a vlastnosti výběru |
| Uprostřed | právě jedna scéna podle zvolené záložky |
| Vpravo | záložky **Projektor** a **Materiál** |
| Dole | časová osa (jen v režimu Animace) |

**Pracovní pohled** ukazuje mřížku, obrysy a jehlan projektoru. **Projekční výstup** jen to, co by vysílal projektor.

## Objekty

- **+ Krychle / + Koule** přidá bílý objekt o velikosti 1 m na podlahu vpravo od ostatních a označí ho.
- **Duplikovat** (`Ctrl+D`) zkopíruje označené včetně klíčů a materiálů, posune kopie vedle originálů a označí je. Kopie celé skupiny tvoří novou skupinu.
- **Smazat** (`Delete`) odstraní označené; aspoň jeden objekt musí zůstat.
- **Přejmenování:** dvojklik na název objektu nebo skupiny (u skupiny i tlačítko **přejmenovat**). `Enter` nebo klik jinam potvrdí, `Esc` zruší.
- Koule nemá samostatné stěny; materiál platí pro celý povrch.

## Zpět a Znovu

`Ctrl+Z` vrací, `Ctrl+Y` (nebo `Ctrl+Shift+Z`) opakuje; totéž tlačítky **Zpět** a **Znovu**. Vrací se vše, co se ukládá do projektu: polohy, klíče, objekty, skupiny, materiály, projektor, délka klipu a smyčka. Jedno tažení posuvníku nebo jeden souvislý let kamerou je jeden krok. Pamatuje se 200 kroků; nový nebo otevřený projekt historii vymaže. Nevrací se výběr, pohled, čas ani dočasné živé hodnoty z Monster módu. Při psaní do pole se `Ctrl+Z` týká textu. V Monster módu je vypnuté.

## Posuvníky

Vlastnosti i záložka Projektor mají u každé osy šipky **◀ ▶**, posuvník a číselné pole. Kliknutí na šipku posune hodnotu o kousek (poloha 0,05 m, rotace 5°, měřítko 0,05, velikost skupiny 5 %; u projektoru 0,1 m, 2° a 1° zorného úhlu). Posuvník má omezený rozsah (posun ±5 m, rotace ±180°, měřítko 0,1–4); přesnější nebo větší hodnotu napište do pole. Řádek **Vše** u měřítka nastaví všechny tři osy najednou.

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

Hodnoty se počítají od stavu, ve kterém jste začali: tažením zpět na `0` se vše vrátí. Po změně času, režimu nebo po úpravě některé kostky zvlášť začínají znovu od nuly. Při zvětšování se středy nehýbou, takže se kostky mohou začít prolínat. V režimu **Animace** jde o rozpracovanou pózu všech označených; **+ Vložit klíč** a **Smazat klíč** platí pro všechny.

## Materiály

Vše je v záložce **Materiál** vpravo. Materiály ani živé zásahy nikdy nevytvářejí, neposouvají ani nemažou klíče.

1. **+ Nový materiál** vytvoří variantu. **Duplikovat** udělá nezávislou kopii (vypadá jako originál, ale není nikde přiřazená). **Smazat** se potvrzuje druhým klikem; plochy s materiálem ho ztratí.
2. Označte objekty (jeden, více, nebo celou skupinu). V části **Přiřazení** vyberte v rozbalovacím seznamu **Celý povrch** materiál. **Bílý vzhled označeným** odebere materiál objektu i všech stěn.
3. V části **Upravuješ: …** vidíte, kde je materiál použitý, a nastavíte název, mapování, barvu vzoru a pozadí a výchozí rychlost, hustotu a šířku (velikost). U posuvníků jsou šipky **◀ ▶** (rychlost a šířka 0,05, hustota 0,1). Úprava se projeví všude, kde je materiál použit.

**Efekty.** Volba **Efekt** nad nastavením materiálu; po změně dostanou posuvníky výchozí hodnoty nového efektu.

| Efekt | Co dělá | Posuvníky |
|---|---|---|
| **Pruhy** | šikmé pruhy jedním směrem | rychlost, hustota, šířka pruhu |
| **Bubliny** | stoupající bubliny různých velikostí | rychlost, hustota, velikost bubliny |
| **Kolečka** | soustředné kruhy šířící se ze středu každé stěny (přes sestavu ze středu sestavy) | rychlost, hustota, šířka kruhu |

**Každá stěna zvlášť:** u označené krychle (nebo více krychlí) je pod **Celý povrch** šest řádků – Čelo, Pravý bok, Levý bok, Horní, Zadní, Spodní – a každý má vlastní rozbalovací seznam. Vyberte materiál; **jako povrch** přepsání odebere a stěna znovu převezme **Celý povrch**. V seznamu je i **+ Nový materiál**, který vytvoří další materiál (s jinou barvou) a rovnou ho dá na danou stěnu. Při více označených krychlích seznam ukáže „různé“, pokud se stěny liší, a volba se použije na všechny. Stěny jsou v osách krychle: „Čelo“ zůstane čelem i po otočení. Změna materiálu celého povrchu přepsání stěn zachová. Přiřazení se ukládá do projektu.

**Mapování**

| Režim | Co uvidíte |
|---|---|
| **Na objektu** | vzor drží na kostce; posun a otočení ho nesou s sebou, přes hrany navazuje. Zvětšení kostky zvětší i vzor. |
| **Přes sestavu** | všechny kostky řežou jedno pole v prostoru; pruh na sousední kostce pokračuje a posunutá kostka polem prochází. |

**Koule** nesou vzor vždy s sebou (i při mapování Přes sestavu) a bubliny na nich mají vlastní výpočet: jsou kulaté, stoupají a u povrchu vyrůstají a mizí. Na kostkách bubliny přes hranu čelo–pravý bok navazují; na horní a spodní stěně tvoří vlastní pole. Pruhy mají jeden pevný šikmý směr. Přes hranu čelo–pravý bok pokračují rovně (při pohledu zleva se na hraně čelo–levý bok lomí do tvaru V, ale také navazují). Mezi vedle sebe stojícími kostkami je 4cm mezera, ve které může být vidět boční stěna sousední kostky.

Efekt svítí přímo zvolenými barvami, bez stínování. Aby byl v pracovním pohledu vidět tvar, kreslí se obrysy hran (zaškrtávátko **Hrany**); do projekčního výstupu se nedostanou.

Efekt běží pořád, i když animační osa stojí; přetáčení ani smyčka klipu ho nerestartují.

## Pozice materiálu (klávesy 1–9)

Každý materiál má vlastních devět pozic. Pozice pamatuje efekt, barvy, mapování a parametry toho jednoho materiálu; přiřazení objektům a stěnám se přepnutím nemění.

| Akce | Výsledek |
|---|---|
| klik na **prázdnou** pozici | uloží do ní současnou podobu (i s živými hodnotami) |
| klik na obsazenou pozici | přepne na ni |
| klávesa nad písmeny (Monster mód) | totéž pro materiál vybraný nahoře; prázdná pozice nic neudělá |
| **Smazat pozici N** | pozici vyprázdní; materiál vypadá dál stejně, ostatní čísla zůstanou |

Po uložení nebo přepnutí se **všechny úpravy materiálu hned ukládají do té pozice** (lišta píše **Úpravy se ukládají do pozice N**). Ostatní pozice se nemění. Nová podoba se tedy dělá takto: klik na prázdnou pozici (vznikne kopie současné) → změnit efekt, barvy, posuvníky.

Přepnutí pozice nezmění čas, přehrávání ani klíče a nepočítá se jako neuložená změna. Do souboru se pozice uloží pomocí **Uložit** (`Ctrl+S`).

## Vzhledy celé sestavy (Shift + 1–9)

Na rozdíl od pozice materiálu mění vzhled **všechny materiály i přiřazení najednou**. Je v záložce **Materiál** i v Monster módu pod rozbalovacím nadpisem.

Vzhled je zachycená podoba materiálů celé sestavy: přiřazení objektům a stěnám, barvy, mapování a parametry, jak jsou právě vidět (včetně živých). Neobsahuje polohy, klíče, kamery ani polohu pruhu. Lišta vzhledů je v Monster módu a nahoře v záložce Materiál.

| Akce | Význam |
|---|---|
| **Zachytit nový** | uloží viditelný stav do vybrané pozice; je-li obsazená, do první volné |
| klik na obsazenou pozici, **Vyvolat** | okamžitě zobrazí vzhled |
| **Aktualizovat** | přepíše vybraný vzhled tím, co je vidět; číslo a název zůstanou |
| **Přejmenovat** | `Enter` potvrdí, `Esc` zruší |
| **Smazat** | potvrzuje se druhým klikem; ostatní vzhledy si nechají čísla a obraz se nezmění |

Prázdnou pozici vyberete kliknutím; na obraze se nic nestane. Aktivní vzhled je zvýrazněný a lišta píše **Úpravy se ukládají do: …**.

**Ukládání úprav.** Jakmile vzhled vyvoláte (klávesou nebo klikem), všechny úpravy materiálů – posuvníky, barvy, mapování, přiřazení stěn – se do něj hned ukládají:

- co mají ostatní vzhledy **stejné**, změní se i v nich (modré čelo upravené ve vzhledu 1 je upravené i ve 2),
- čím se vzhledy **liší**, změní se jen v tom aktivním (červený bok).

**Zachytit nový** vzhled neaktivuje, takže další úpravy jsou jen ve scéně. Nový rozdíl vytvoříte takto: nastavit → **Zachytit nový** → změnit → **Zachytit nový**. Potom vzhledy vyvolávejte a dolaďujte. Když mají dva vzhledy něco stejného a chcete to rozlišit: **Neukládat**, upravit a **Aktualizovat** vybranou pozici. Nechtěnou úpravu vrátí `Ctrl+Z` v editoru (v Monster módu je vypnuté).

**Klávesy.** V Monster módu `Shift` + klávesa horní číselné řady vyvolá vzhled 1–9, samotná klávesa přepne pozici materiálu. Rozhoduje poloha klávesy, ne napsaný znak (česky `+ ě š č ř ž ý á í`), bez ohledu na Num Lock; numerický blok nefunguje. Klávesa nikdy nic neuloží ani nesmaže, držení ji neopakuje. Při psaní názvu nebo čísla do pole patří klávesy poli.

**Vzhled a pozice materiálu** se navzájem nepřepisují: přepnutí pozice vzhled odpojí a vyvolání vzhledu odpojí pozice. Uložené obojí zůstává.

**Vzhled a scéna.** Vyvolání nastaví materiály a přiřazení scény podle vzhledu; čas, přehrávání, klíče ani poloha pruhů se nemění a samotné přepnutí se nepočítá jako neuložená změna. Při otevření projektu se vzhled shodný se scénou rovnou aktivuje. Úpravy si uložte pomocí **Uložit** (`Ctrl+S`).

## Shaderová dílna

**Materiál → Otevřít v Shaderové dílně**. Vlastní shadery se pak objeví i v řádku **Efekt**. Podrobně v [SHADEROVA_DILNA.md](SHADEROVA_DILNA.md).

## Monster mód

Klikněte nahoře na záložku **Monster mód** (nebo vpravo na **▶ Monster mód**). Zůstane projekční obraz, volba materiálu, jeho devět pozic, **Efekt** a tři posuvníky s velkými šipkami **◀ ▶**.

- **Materiál:** tlačítka s názvy (v barvě materiálu); vybraný ovládají posuvníky i klávesy `1`–`9`.

- Změny jsou vidět okamžitě. Rychlost 0 pruh zastaví na místě, po zvýšení pokračuje odtud.
- **Bez aktivní pozice a vzhledu** jsou posuvníky dočasné a uložení projektu zapíše jen uložené výchozí hodnoty. **S aktivní pozicí nebo vzhledem** se zapisují hned.
- **Použít jako výchozí hodnoty materiálu** je přenese do projektu (pak ho uložte). **Vrátit živé změny** je zahodí.
- Dočasné hodnoty platí i po návratu do editoru, dokud je nepotvrdíte nebo nevrátíte. Při novém/otevřeném projektu a po zavření aplikace zaniknou **bez dotazu**.
- `Mezerník` spustí/pozastaví animaci kostek, `Home` ji přetočí, `1`–`9` přepínají pozice materiálu, `Shift+1`–`9` vzhledy, `Ctrl+S` uloží, `Esc` vrátí do editoru. Ostatní zkratky jsou vypnuté, aby se scéna při hraní omylem nezměnila. Pokud má animace běžet dokola, zapněte předem **Smyčku**.

## Rozmístění a animace

- **Rozmístění** mění *základní polohu* – místo, kde stojí skutečná krabice. Animace se v tomto režimu nezobrazuje.
- **Animace** mění *pózu vůči základu*. Posun 0, rotace 0 a měřítko 1 znamenají „beze změny“. Posun je v osách scény (X doprava, Y nahoru, Z k divákovi), rotace v osách kostky. Klíče základní polohu nikdy nepřepíšou.

**Klíč nikdy nevznikne sám.** V režimu Animace upravíte pózu, zvolíte čas a stisknete **+ Vložit klíč** (`K`). Dokud to neuděláte, je póza jen rozpracovaná:

- zůstane zobrazená i po posunu času (takže lze nejdřív upravit a teprve potom zvolit čas), jen během přehrávání se ukazuje animace,
- u objektu v seznamu je „• póza bez klíče“ a ve vlastnostech upozornění s tlačítky **+ Vložit klíč** a **Zahodit úpravu**,
- neukládá se do souboru; před Nový, Otevřít a zavřením se aplikace zeptá.

`Ctrl+Z` nejdřív zahodí rozpracované pózy, teprve další stisk vrací kroky projektu. **K pohybu jsou potřeba aspoň dva klíče v různých časech** – obvykle jeden v čase 0 v základní póze a druhý později.

## Od spuštění k první vlastní animaci

1. Spusťte `cargo run`. Uvidíte čtyři kostky.
2. V režimu **Rozmístění** klikněte na horní pravou kostku. Vpravo nastavte `Pozice Z` na `-0.4` (dozadu) a `Rotace Y` na `20`.
3. Nahoře přepněte na **Animace**. Dole nastavte **Délka klipu** na `4`.
4. V čase `0` stiskněte **+ Vložit klíč** (výchozí póza). Do pole **Čas** zadejte `2`, vlevo nastavte `Posun X` na `0.8` a `Rotace Y` na `45` a znovu vložte klíč.
5. **Čas** `4`: vraťte `Posun X` na `0` a `Rotace Y` na `0` a vložte třetí klíč.
6. Zaškrtněte **Smyčka** a stiskněte **▶ Přehrát**.

**Nejdřív nastavte čas, potom upravte kostku.**

Zvětšování: v čase `0` vložte klíč, přejděte na čas `5`, dejte **Měřítko – Vše** na `2`, vložte klíč a přehrajte.

## Časová osa

- Klik nebo tažení po ose nastaví čas (po 0,01 s; v blízkosti klíče vybrané kostky se přichytí na klíč).
- Pole **Čas** přijímá přesnou hodnotu s rozlišením 1 ms.
- Žluté kosočtverce jsou klíče označených objektů; pod osou jsou i jako tlačítka s časem.
- **Přesun klíče:** chytněte kosočtverec myší a přetáhněte na jiný čas; klíč se přesune po puštění. Na čas, kde už ten objekt klíč má, přesunout nelze. Při více označených se přesunou klíče všech v tom čase. Vrátí ho `Ctrl+Z`.
- **Délka klipu:** pole, šipky **◀ ▶** (o 1 s) a **+5 s**; nejvýše 3600 s.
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

Tlačítko **Vstoupit do kamery** (vpravo v záložce Projektor nebo nad projekčním výstupem) přepne na projekční výstup a umožní projektor řídit jako postavu ve hře:

| Akce | Ovládání |
|---|---|
| Vpřed / vzad **ve směru pohledu** | šipka nahoru / dolů, `W` / `S`; vpřed i obě tlačítka myši |
| Otáčení | šipka vlevo / vpravo, `A` / `D` |
| Úkrok | `Q` / `E` |
| Svisle výš / níž | kolečko myši nad obrazem (asi 0,2 m na zub), `PageUp` / `PageDown` |
| Rychleji | držet `Shift` |
| Rozhlížení | tažení levým nebo pravým tlačítkem po obrazu |
| Odejít | `Esc` nebo **Opustit kameru** |

Létá se tam, kam se díváte: zamiřte myší vzhůru a držte obě tlačítka (nebo `W`) – stoupáte; zamiřte dolů – klesáte. Při vodorovném pohledu zůstává výška stejná. Úkrok `Q` / `E` je vždy vodorovný. Projektor lze dostat i pod podlahu. Změny se ukládají do projektu (poloha projektoru není animovaná). **Výchozí poloha projektoru** vrátí tovární nastavení.

## Soubory

- **Uložit** zapíše do aktuálního souboru; u nového projektu se zeptá na místo.
- **Uložit jako…** vždy otevře dialog.
- **Otevřít…** nejdřív soubor celý zkontroluje. Když je vadný, zobrazí se červená zpráva a váš projekt zůstane.
- Při Nový, Otevřít nebo zavření okna s neuloženými změnami se aplikace zeptá. Okna Otevřít a Uložit jako jsou systémová a patří hlavnímu oknu; po dobu jejich zobrazení hlavní okno nereaguje (ani na křížek), proto je nejdřív potvrďte nebo zrušte.

## Klávesové zkratky

| Zkratka | Akce |
|---|---|
| `Ctrl+N` / `Ctrl+O` | Nový / Otevřít |
| `Ctrl+S` / `Ctrl+Shift+S` | Uložit / Uložit jako |
| `Mezerník` | přehrát / pauza (v režimu Animace) |
| `Home` | na začátek |
| `K` | vložit nebo nahradit klíč |
| `Ctrl+G` | skupina z označených |
| `Ctrl+Z` / `Ctrl+Y` | zpět / znovu |
| `Ctrl+D` | duplikovat |
| `Delete` | smazat objekty |
| `F` | výchozí pracovní pohled |
| `Esc` | opustit kameru projektoru nebo Monster mód |
| `1`–`9` (horní řada) | v Monster módu přepnout pozici vybraného materiálu |
| `Shift+1`–`9` | v Monster módu vyvolat vzhled celé sestavy |
| `Ctrl+Enter` | v dílně Vyzkoušet |

Zkratky neplatí, když píšete do pole.
