# Ovládání

## Tři fáze

Nahoře se přepíná **1 · Scéna a animace**, **2 · Projektor**, **3 · Monster mód**. Fáze mění, co je vidět, co se dá vybrat a co dělají klávesy. **Shaderová dílna** je samostatné tlačítko vedle nich.

| Fáze | Co vidíte | Co se dá měnit |
|---|---|---|
| **1 · Scéna a animace** | pracovní pohled, seznam objektů a skupin, vlastnosti, časová osa, vpravo **Materiály a stěny** | objekty, skupiny, klíče, přiřazení materiálů |
| **2 · Projektor** | projekční náhled, ovládání projektoru, přehrávání | jen virtuální projektor |
| **3 · Monster mód** | projekční obraz, **CÍL** a **MATERIÁL / EFEKT** | vzhled zvoleného cíle |

Ve fázích 2 a 3 `Delete`, `K`, `Ctrl+D` ani `Ctrl+G` nic neudělají. Výběr ze scény zůstane, jak byl.

## Objekty

- **+ Krychle / + Koule** přidá bílý objekt o velikosti 1 m na podlahu vpravo od ostatních a označí ho.
- **Duplikovat** (`Ctrl+D`) zkopíruje označené včetně klíčů a materiálů, posune kopie vedle originálů a označí je. Kopie celé skupiny tvoří novou skupinu.
- **Smazat** (`Delete`) odstraní označené; aspoň jeden objekt musí zůstat.
- **Přejmenování:** dvojklik na název objektu nebo skupiny (u skupiny i tlačítko **přejmenovat**). `Enter` nebo klik jinam potvrdí, `Esc` zruší.
- Válec, kužel i jehlany mají vlastní stěny (plášť, podstavy, strany); koule a sken ne, tam materiál platí pro celý povrch.

**Tvary:** krychle, koule, válec, kužel a jehlan se čtyřmi nebo třemi boky. V měřítku 1 mají šířku, výšku i hloubku 1 m, takže v poli **Rozměry [m]** píšeš rovnou metry (0,2 = 20 cm). Vlastní materiál na stěnu jde dát jen krychli.

## Zpět a Znovu

`Ctrl+Z` vrací, `Ctrl+Y` (nebo `Ctrl+Shift+Z`) opakuje; totéž tlačítky **Zpět** a **Znovu**. Ve fázi 1 se vrací vše, co se ukládá do projektu (i změny udělané v Monster módu). Ve fázi **Projektor** vrátí jen kroky, které měnily pouze projektor. V **Monster módu** vrací jen změny vzhledu (efekt, barvy, posuvníky, pozice materiálu a vzhledy), nikdy stavbu scény, klíče ani projektor; přehrávání běží dál. Samotné vyvolání uložené pozice klávesou se jako krok nepočítá, když nic neuloženého nepřepsalo. Jedno tažení posuvníku nebo jeden souvislý let kamerou je jeden krok; pamatuje se 200 kroků.

## Posuvníky

Vlastnosti i fáze Projektor mají u každé osy šipky **◀ ▶**, posuvník a číselné pole. Kliknutí na šipku posune hodnotu o kousek (poloha 0,05 m, rotace 5°, měřítko 0,05, velikost skupiny 5 %; u projektoru 0,1 m, 2° a 1° zorného úhlu). Posuvník má omezený rozsah (posun ±5 m, rotace ±180°, měřítko 0,1–4); přesnější nebo větší hodnotu napište do pole. Řádek **Vše** u měřítka nastaví všechny tři osy najednou.

**Kolečko myši** nad posuvníkem mění hodnotu: jeden zub = jeden krok šipky. Panel se přitom neposouvá. Platí to i pro posuvníky v Monster módu, v Shaderové dílně a ve Scan dílně.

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

## Hudba

Panel vpravo ve fázi 1 nad Shaderdexem. V nabídce se vybere, odkud se zvuk bere: **Zvuk z počítače** (co hraje z přehrávače nebo prohlížeče), **vstup zvukovky** (linka z mixáku, mikrofon) nebo **Demo** s falešným beatem na nastaveném tempu. **↻** znovu projde zvukovky, **zesílení** přitáhne tichý vstup a **žánr** nastaví rozsah tempa, ve kterém se odhad hledá.

Měřáky ukazují pásma **bass / mid / treb**, hlasitost, změnu spektra, bliknutí na každý kick a odhadnuté tempo; v Monster módu je nad materiálem jejich zkrácená podoba. Shadery dostanou hudbu jako `s.bass`, `s.kick`, `s.beat` a spol. – celý seznam i hotová šablona **Zvuk** jsou v [HUDBA.md](HUDBA.md). Při vypnutém vstupu je všechno nula, takže vzory stojí jako dřív.

## Shaderdex

Nad panelem materiálů ve fázi 1. Rozbalí se kliknutím na nadpis a ukáže seznam všech efektů: vestavěné a pod nimi tučně shadery projektu. Vybraný efekt se živě kreslí na třech tvarech vedle sebe – **na kouli**, **na krabici** (obojí je projekce na tvar) a **na ploše** (samotný shader ve čtverci, nezkresleně). Vzor se hýbe sám, i když animace stojí.

Hodnoty posuvníků jsou výchozí z kódu shaderu, ne ty z materiálu: ukázka říká, jak efekt vypadá, ne jak je právě nastavený. **Dát materiálu „…“** nasadí vybraný efekt na materiál, se kterým se právě pracuje. Vestavěné **Pruhy**, **Bubliny** a **Kolečka** kreslí ve scéně základní materiál, takže se v ukázce ukazuje jejich shaderová podoba ze šablony; vypadá stejně.

Zavřený Shaderdex nic nekreslí ani nepočítá.

## Materiály

Vše je ve fázi 1 v panelu **Materiály a stěny** vpravo. Úprava materiálu tady platí **všude, kde je použitý**; úpravu jen pro skupinu nebo objekt dělá Monster mód. Materiály ani živé zásahy nikdy nevytvářejí, neposouvají ani nemažou klíče.

1. **+ Nový materiál** vytvoří variantu. **Duplikovat** udělá nezávislou kopii (vypadá jako originál, ale není nikde přiřazená). **Smazat** se potvrzuje druhým klikem; plochy s materiálem ho ztratí.
2. Označte objekty (jeden, více, nebo celou skupinu). V části **Přiřazení** vyberte v rozbalovacím seznamu **Celý povrch** materiál. **Bílý vzhled označeným** odebere materiál objektu i všech stěn.
3. V části **Upravuješ: …** vidíte, kde je materiál použitý, a nastavíte název, mapování, barvu vzoru a pozadí a rychlost, hustotu a šířku (velikost). U posuvníků jsou šipky **◀ ▶** (rychlost a šířka 0,05, hustota 0,1). Úprava se projeví všude, kde je materiál použit.

**Skupiny materiálů.** Tlačítko **+ Skupina** u nadpisu **Materiály** založí přihrádku pro třídění dlouhého seznamu (třeba „Stěny“, „Podlaha“, „Zkoušky“). Materiál do ní přesunete **pravým tlačítkem** na jeho řádku → jméno skupiny; **Bez skupiny** ho vyndá zpět. Dvojklik na název skupiny ji přejmenuje, **✖** ji zruší – materiály v ní zůstanou, jen bez skupiny. Skupina nic nevykresluje a na vzhled nemá žádný vliv, jen třídí panel; nesouvisí se skupinami objektů (`Ctrl+G`). Ukládá se s projektem.

**Název jde s efektem.** Název, který dala aplikace (`Pruhy 7`), se po přepnutí efektu přejmenuje (`Kolečka 7`); vlastní název (`Modré čelo`) zůstane.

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
| **Přes sestavu** | všechny kostky řežou jedno pole podle základního rozložení; pruh na sousední kostce pokračuje. Při animaci si kostka svůj výřez nese s sebou. |

**Koule** nesou vzor vždy s sebou (i při mapování Přes sestavu) a bubliny na nich mají vlastní výpočet: jsou kulaté, stoupají a u povrchu vyrůstají a mizí. Na kostkách bubliny přes hranu čelo–pravý bok navazují; na horní a spodní stěně tvoří vlastní pole. Pruhy mají jeden pevný šikmý směr. Přes hranu čelo–pravý bok pokračují rovně (při pohledu zleva se na hraně čelo–levý bok lomí do tvaru V, ale také navazují). Mezi vedle sebe stojícími kostkami je 4cm mezera, ve které může být vidět boční stěna sousední kostky.

Efekt svítí přímo zvolenými barvami, bez stínování. Aby byl v pracovním pohledu vidět tvar, kreslí se obrysy hran (zaškrtávátko **Hrany**); do projekčního výstupu se nedostanou.

Efekt běží pořád, i když animační osa stojí; přetáčení ani smyčka klipu ho nerestartují.

## Monster mód

Vlevo **CÍL — kde hraju** (skupiny a objekty), vpravo **EFEKT — co měním**, uprostřed projekční obraz. Vyberte cíl, klikněte na efekt a hrajte posuvníky; nic se nemusí označovat ani kopírovat ručně. **Šipky nahoru/dolů** listují cíli (nejdřív skupiny, pak objekty), **šipky vlevo/vpravo** efekty.

Efekty: **Pruhy, Bubliny, Kolečka, Voda, Mráz, Sníh, Láva, Oheň, Pixely, Neon hrany, Ocel, Matný, Beton, Kaleidoskop** a vlastní shadery projektu. Voda až Kaleidoskop si při výběru nastaví vlastní barvy (dají se změnit). Mráz zarůstá od hran a zase taje; s rychlostí 0 drží stav podle posuvníku **Zamrznutí**. Neon hrany svítí jen na hranách, na kouli po obrysech stěn krychle. **Ocel, Matný** a **Beton** jsou klidné pevné materiály (rychlost hýbe jen odleskem nebo světlem, 0 je zastaví), **Kaleidoskop** jsou do sebe vnořené točící se mnohoúhelníky. Vzor drží na objektu i při otáčení a posunu (**Přes sestavu** navazuje mezi objekty v základním rozložení); jen sníh padá a oheň šlehá vždy v prostoru vzhůru.

| Cíl | Jak se změna projeví |
|---|---|
| **Skupina** | jen na členech skupiny; objekt mimo ni se nezmění, ani když měl stejný materiál |
| **Objekt** | jen na tom jednom objektu |
| **Sdílený materiál** | všude, kde je materiál použitý; panel místa vypíše |

- **Místní kopie.** Skupina a objekt mění materiál celého povrchu. Používá-li ho i něco jiného, vznikne při první změně kopie jen pro cíl (`Základ · Horní kostky`) a ta se pak používá dál. Po vyvolání vzhledu se znovu použije tatáž, nehromadí se.
- **Stěny.** Výslovně přiřazené stěny zůstanou. **Na celé objekty včetně stěn** je přepíše, jen uvnitř cíle.
- Mají-li členové skupiny různé materiály, první změna je sjednotí podle prvního; panel to píše.
- **Převzít vzhled z materiálu** dá cíli efekt, barvy a hodnoty jiného materiálu.
- Posuvníky mění **živý výsledek scény**. Ten se uloží s projektem (`Ctrl+S`); pozice a vzhledy se jím nepřepíšou.
- `Mezerník` přehraje/pozastaví, `Home` na začátek, `Ctrl+S` uloží, `Esc` vrátí do scény. Přepnutí cíle, materiálu ani efektu nezastaví přehrávání, nepřevine čas a nezmění záběr.

### Pult: F1–F8 a Shift+F1–F8

Prvních **osm skupin** má svou klávesu: `F1` až `F8` rovnou přepnou cíl, bez hledání v seznamu. Číslo klávesy je napsané na tlačítku skupiny, takže je vidět, co je kde. `Shift+F1` až `Shift+F8` nasadí na současný cíl **první až osmý efekt** v tom pořadí, v jakém stojí v mřížce (nejdřív vestavěné, pak shadery projektu). Šipky vlevo/vpravo efekty dál listují.

### Živá jízda (`R` a `P`)

Nahrávka toho, co při hraní děláš s jedním cílem, která se pak přehrává pořád dokola, zatímco hraješ na jiné skupině.

| Klávesa | Co udělá |
|---|---|
| `R` | začne nahrávat na vybraném cíli; druhý stisk nahrávání ukončí a rovnou pustí smyčku |
| `P` | smyčku zastaví nebo znovu pustí |
| **✖** v panelu | nahrávku zahodí |

Zapisuje se přepnutí efektu, tah posuvníkem, barva i vyvolaná pozice materiálu — a jejich časy. Délka smyčky je doba, po kterou jsi nahrával, takže konec nahrávání trefuj do rytmu. Jedna nahrávka na cíl; nová nahrávka na tomtéž cíli tu starou přepíše. Tlačítko skupiny ukazuje **●** při nahrávání, **▶** když smyčka hraje a **⏸** když jen leží.

Jízda je představení, ne úprava projektu: **zastavení smyčky vrátí cíl do podoby, v jaké byl před nahráváním**, a celá jízda je v historii jeden krok (`Ctrl+Z` ji vrátí celou). Nahrávky se ukládají s projektem, takže se dají nachystat doma. Nejvýš 32 nahrávek, 4096 zásahů a 10 minut na jednu.

## Pozice materiálu (klávesy 1–9) a vzhledy sestavy (Shift + 1–9)

Jedno pravidlo pro obojí: **vyvolání načte, posuvník mění živý výsledek, uložené přepíše jen Uložit / Aktualizovat.**

| Akce | Pozice materiálu | Vzhled celé sestavy |
|---|---|---|
| co obsahuje | efekt, barvy, mapování, hodnoty jednoho materiálu | všechny použité materiály a přiřazení objektům a stěnám |
| uložit poprvé | klik na prázdnou pozici | **Zachytit nový** |
| vyvolat | klávesa nebo klik | `Shift` + klávesa nebo klik |
| přepsat | **Aktualizovat pozici N** | **Aktualizovat** |
| smazat | **Smazat pozici N** | **Smazat** (druhým klikem) |

Panel ukazuje, když se živý výsledek od uloženého liší. U skupiny patří pozice jejímu vlastnímu materiálu; dokud ho nemá, nabízí pozice toho výchozího. Klávesy v Monster módu míří na vybraný cíl; prázdná pozice nic neudělá.

Rozhoduje poloha klávesy, ne napsaný znak (česky `+ ě š č ř ž ý á í`), bez ohledu na Num Lock; numerický blok nefunguje. Držení neopakuje; při psaní do pole patří klávesy poli. Vyvolání nemění čas, přehrávání, klíče ani fázi vzoru; úpravu, kterou přepsalo, vrátí `Ctrl+Z`.

## Shaderová dílna

Tlačítko **Shaderová dílna** vedle fází, nebo **Otevřít v Shaderové dílně** u ovládaného materiálu. Otevřena z Monsteru ze skupiny či objektu nabízí **Použít na „…“** – shader dostane jen ten cíl. Po zavření se vrátíte do stejné fáze se stejným cílem. Podrobně v [SHADEROVA_DILNA.md](SHADEROVA_DILNA.md).

**Víc shaderů najednou:** tlačítko **📂 Přidat shadery ze souborů** v panelu **Materiály a stěny** (fáze 1) nebo **📂 Přidat soubory do efektů** v dílně vybere i několik souborů `.wgsl` naráz (v dialogu je označte `Ctrl` nebo `Shift`) a přidá je mezi efekty. Scéna ani materiály se nemění; u souborů, které neprošly, zpráva říká proč, a celá dávka je jeden krok `Ctrl+Z`.

## Scan dílna

Tlačítko **Scan dílna** vedle Shaderové dílny udělá z fotek předmětu 3D objekt.

1. Foť proti jednobarevnému pozadí, ze stejné výšky a vzdálenosti. Pohled shora: předek předmětu dole ve fotce.
2. **Sada pozic** (4, 5, 8, 12) a **Přidat fotky** (naplní prázdné pozice po řadě), nebo jen Přidat fotky. U každé fotky jde změnit pohled.
3. Na záložce **Maska** oprav výřez štětcem a gumou (pravé tlačítko maže). **Vzorek pozadí** pomůže, když automatika netrefí.
4. Zadej **skutečnou výšku** a dej **Sestavit** (Ctrl+Enter).
5. **Použít jako objekt** přidá bílý objekt do scény, **Uložit jako model** jen uloží model do projektu, export do GLB (m), OBJ (cm) a STL (mm).

Když náhled neodpovídá fotkám nebo nastavení, použití je zakázané. S jedním označeným skenem se po sestavení ptá, jestli model nahradit. Odchod (Esc) s nepoužitým návrhem se potvrzuje.

## Rozmístění a animace

- **Rozmístění** mění *základní polohu* – místo, kde stojí skutečná krabice. Animace se v tomto režimu nezobrazuje.
- **Animace** mění *pózu vůči základu*. Posun 0, rotace 0 a měřítko 1 znamenají „beze změny“. Posun je v osách scény (X doprava, Y nahoru, Z k divákovi), rotace v osách kostky. Klíče základní polohu nikdy nepřepíšou.

**Otáčení** se mezi klíči počítá přesně podle čísel: `0 → 360` je celá otáčka, `90 → −90` jde zpátky přes nulu. Pro točení pořád stejným směrem přičítejte: `0, 90, 180, 270, 360, 450…`. Posuvník rotace v animaci sahá celou otáčku na obě strany od minulého klíče. Aby kostka chvíli stála, dejte dva klíče se stejným úhlem.

**Klíč nikdy nevznikne sám.** V režimu Animace upravíte pózu, zvolíte čas a stisknete **+ Vložit klíč** (`K`). Dokud to neuděláte, je póza jen rozpracovaná:

- zůstane zobrazená i po posunu času (takže lze nejdřív upravit a teprve potom zvolit čas), jen během přehrávání se ukazuje animace,
- u objektu v seznamu je „• póza bez klíče“ a ve vlastnostech upozornění s tlačítky **+ Vložit klíč** a **Zahodit úpravu**,
- neukládá se do souboru; před Nový, Otevřít a zavřením se aplikace zeptá.

`Ctrl+Z` nejdřív zahodí rozpracované pózy, teprve další stisk vrací kroky projektu. `Ctrl+Y` zahozenou pózu vrátí zpátky, dokud ji nepřebije novější úprava. **K pohybu jsou potřeba aspoň dva klíče v různých časech** – obvykle jeden v čase 0 v základní póze a druhý později.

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
| Postavit se k projektoru | tlačítko **Pohled projektoru** v pravém horním rohu pohledu |

**Pohled projektoru** postaví pracovní kameru na místo projektoru a natočí ji stejným směrem, takže je z fáze 1 vidět, co projektor zabírá. Projektorem to nehýbe. Pracovní kamera má vlastní zorný úhel a nepřebírá náklon ani posun objektivu, takže jde o přiblížení – přesný obraz ukazuje fáze 2. Pak se dá normálně obíhat: střed otáčení zůstane před kamerou u scény.

## Fáze Projektor

Připojení skutečného projektoru a srovnání obrazu na krabice popisuje [PROJEKTOR.md](PROJEKTOR.md).

Připravit se dá i bez připojeného projektoru: **Pozice**, **Směr pohledu** (X sklon, Y otočení, Z náklon) a **Velikost záběru** (svislý zorný úhel; menší = přiblížení) a **Posun objektivu** (kladné Y = obraz jde nahoru, jako u projektoru na stole). Objekty se nemění. Nastavení se ukládá s projektem a Monster mód ukazuje přesně tentýž obraz. Dole je jen přehrávání. Pracovní kamera se projektorem nemění a neukládá se.

### Vstup do kamery projektoru

Tlačítko **Vstoupit do kamery** ve fázi Projektor umožní projektor řídit jako postavu ve hře:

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

### Úprava tvaru krabic

Tlačítko **Upravit tvar krabic** ve fázi Projektor ukáže v náhledu modré kroužky na rozích všech předmětů. Tažením za roh se celý tvar protáhne a protější roh zůstane na místě, takže se krabice v programu dá dotáhnout na rozměr té skutečné bez měření metrem. U vybraného rohu se píše jméno krabice a její rozměry v centimetrech; šipky posunou o pixel, se `Shift`em o deset, tažení se `Shift`em je jemné, `Ctrl+Z` vrací a `Esc` končí.

Přepnutí do režimu **obraz nemění**: zůstane přesně to, co jste měli před sebou, náhled animace včetně. Mění se **Rozměry** a **Poloha** krabice z fáze 1, nikoli projektor a nikoli animace: táhnete za roh, který vidíte, a program z toho spočítá skutečný rozměr krabice, i když ji zrovna animace zvětšuje nebo posouvá. Hýbe-li se krabice, nejdřív animaci zastavte (mezerník). Hloubku z jednoho pohledu poznat nelze, roh se proto posouvá v rovině obrazu. Podrobně v [PROJEKTOR.md](PROJEKTOR.md).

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
| `Esc` | opustit kameru projektoru, srovnávání nebo Monster mód |
| `B` | tma na projektoru (když svítí) |
| `1`–`9` (horní řada) | v Monster módu vyvolat pozici materiálu cíle |
| `Shift+1`–`9` | v Monster módu vyvolat vzhled celé sestavy |
| šipky ↑ ↓ / ← → | v Monster módu předchozí a další cíl / efekt |
| `Ctrl+Enter` | v dílně Vyzkoušet |

`K`, `Ctrl+G`, `Ctrl+D`, `Delete` a `F` platí jen ve fázi 1. Zkratky neplatí, když píšete do pole.
