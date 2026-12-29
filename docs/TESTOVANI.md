# Testování

## Automatické kontroly

```powershell
cargo fmt --check
```

```powershell
cargo check
```

```powershell
cargo test
```

```powershell
cargo clippy --all-targets
```

Testy jsou v [crates/core/tests/core.rs](../crates/core/tests/core.rs) a běží bez GPU. Kromě M2 (viz níže) pokrývají: interpolaci, rotaci přesně podle čísel (i přes 360°) a převod starších souborů, krajní časy, objekt bez klíčů, nahrazení klíče, skládání základu a animace, automatický klíč včetně klíče v 0 s, skupiny a společnou úpravu (procenta, posun, klíče, uložení, validace), otevření souboru verze 1, řízení projektoru, kroky 2–7 scénáře nad stavem editoru (včetně uložení a načtení), neúspěšné otevření (poškozený, useknutý, cizí, novější, neplatný a neexistující soubor), validaci hodnot, zákaz zkrácení klipu, smyčku, výběr paprskem a ukázkový soubor.

Vrstva Bevy/egui (`crates/editor`) má jediný test – čtení čísel s desetinnou čárkou. Samotné rozhraní a vykreslování **automatické testy nemají**.

## Uživatelské ověření M1 (potvrdil uživatel 9. 12. 2026)

Uživatel osobně provedl tento test: na dvou objektech nastavil každému zvlášť klíče (v čase 0 výchozí a v dalším, u každého jiném čase změněnou velikost a posunutí), přehrál – v pořádku; projekt uložil, aplikaci zavřel, znovu spustil, soubor otevřel a animace se správně přehrála.

Tím jsou potvrzené jen tyto kroky. Ostatní scénáře v tomto dokumentu člověk takto neověřil.

## Ruční převzetí M2

| # | Postup | Očekávaný výsledek |
|---|---|---|
| A | Otevřít starší projekt s animací dvou objektů, přehrát | bílé kostky, původní pohyb |
| B | Označit oba, záložka Materiál, **+ Nový materiál**, **Přiřadit**, mapování Přes sestavu; obletět pracovní kamerou | pruh pokračuje z čela přes hranu na bok; projekce se nemění a vzor po povrchu neklouže |
| C | Přehrát (se Smyčkou), **Monster mód**, Rychlost na 0 a zpět | pruhy se zastaví a rozběhnou bez skoku, kostky se hýbou dál |
| D | Zpět, označit jednu kostku, **Duplikovat**, změnit barvu, vybrat stěnu, **Přepsat stěnu**, pak **Odebrat přepsání** | změní se jen ta stěna; po odebrání původní vzhled |
| E | V Monster módu změnit hodnotu, **Použít jako výchozí**, **Uložit jako** nový soubor, zavřít, otevřít | stejné animace, materiály, stěna i pohled projektoru |

Pro bod B je nejlepší výchozí pohled projektoru (tlačítko **Výchozí poloha projektoru** – mění projekt) nebo hotová ukázka `examples/m2-pruhy.tms.json`.

## Ruční akceptační scénář M1

| # | Postup | Očekávaný výsledek |
|---|---|---|
| 1 | `cargo run` | čtyři bílé kostky ve dvou řadách v obou pohledech |
| 2 | Klik na horní pravou; `Pozice Z = -0.4`, `Rotace Y = 20` | pohne se jen ona; obrys jen v pracovním pohledu |
| 3 | Režim Animace, délka 4. Klíč v 0; v 2 s `Posun X 0.8`, `Rotace Y 45`, klíč; ve 4 s vynulovat, klíč | tři kosočtverce na ose, u kostky „klíčů: 3“ |
| 4 | Přetáhnout na 1 s; zapnout Smyčka a Přehrát | v 1 s posun 0,4 a rotace 22,5°; ve smyčce plynule tam a zpět bez skoku |
| 5 | Během přehrávání oblet, posun, zoom; pak změnit `Pozice X` projektoru | projekční kompozice se při pohybu pracovní kamery nemění; změna projektoru ji změní |
| 6 | Vypnout Náhled animace | kostka přesně v poloze z kroku 2 |
| 7 | Uložit, Nový, Otevřít uložený soubor | stejné rozmístění, klíče, průběh, projektor i smyčka |
| 8 | Otevřít soubor s obsahem `{ poskozeny` | červená chybová zpráva, projekt beze změny |
| 9 | Nový, Animace, klíč v 0; čas 5 s, Měřítko – Vše na 2, klíč, přehrát | bez stisku tlačítka klíč nevznikne; s klíči v 0 a 5 s se kostka plynule zvětšuje |
| 15 | Přetáhnout kosočtverec na jiný čas, pak na obsazený; prodloužit klip **+5 s** a zkusit zkrátit pod poslední klíč | klíč se přesune; obsazený čas a zkrácení aplikace odmítne se zprávou |
| 14 | Krychli v panelu Materiál dát každé stěně jiný materiál (i **+ Nový materiál**), uložit a otevřít; v Monster módu přepínat materiály tlačítky a šipkami měnit hodnoty | stěny drží své materiály; živé hodnoty zůstávají u svých materiálů |
| 12 | Přidat kouli, posunout šipkou ▶, `Ctrl+Z`, `Ctrl+Y`; duplikovat, přejmenovat dvojklikem, smazat a vrátit | každý krok se vrátí a zopakuje |
| 13 | Přepínat záložky Pracovní pohled / Projekční výstup / Monster mód | vždy jedna scéna; Monster bez materiálu napíše, co chybí |
| 11 | Horní levé dát měřítko 0,5; označit ji i Horní pravou, vytvořit skupinu, Velikost `100`, pak `0` | měřítka 1 a 2, po `0` zpět 0,5 a 1 |
| 10 | Vstoupit do kamery: šipky, tažení myší, obě tlačítka, kolečko, `Esc` | létání ve směru pohledu (nahoru i dolů), kolečko mění výšku, návrat do editoru |

## Co skutečně proběhlo (9. 12. 2026, Windows 11, RTX 4080 Laptop, Vulkan)

### Automatické testy

`cargo fmt --check`, `cargo check`, `cargo test` (72 testů), `cargo clippy --all-targets` – bez chyb a varování.

K M2 testy pokrývají: otevření verzí 1 a 2, uložení a načtení verze 3 s klíči dvou objektů a skupinou, že otevření nemění soubor, že práce s materiály nemění klíče, přiřazení více objektům, přednost přepsání stěny, odmítnutí neplatného odkazu a hodnot (včetně toho, že vadný soubor nenahradí scénu), že živá změna nepřepíše uložený materiál, že změna rychlosti nezpůsobí skok fáze a že volba stejného režimu nezastaví přehrávání. **Shader testy nepokrývají** – vyžaduje GPU.

### M2 v běžícím okně (viděl Claude na snímcích, nikoli člověk)

Ovládání nebylo fyzickou myší: dočasný kód (není v repozitáři) vkládal události do egui a ukládal snímky okna. Nativní souborové dialogy se obcházely.

- Shader se přeložil a vykreslil, v logu bez varování a chyb.
- Ukázka: pruh pokračuje z čela na pravý bok, bez bílého švu na zkosené hraně. Barvy pixelů odpovídají zadaným hodnotám přesně.
- Body A–E na uživatelově starším souboru verze 2 (jen čten, nezměněn): označení dvou kostek, přiřazení, Monster mód, rychlost 0 (fáze stála, kostky se hýbaly) a zpět, duplikace, změna barvy výběrem, přepsání a odebrání stěny, potvrzení hodnot, uložení, restart a otevření.
- Porovnání pixelů: oblet pracovní kamerou nezměnil projekci; po návratu pracovní kamery byl obraz totožný; po odebrání přepsání stěny také.
- Otočení kostky o −90° přeneslo přepsané čelo na levý bok.
- Posun kostky spolu s projektorem: v režimu *Na objektu* se vzor nezměnil (12 z 1938 pixelů, vyhlazené hrany), v režimu *Přes sestavu* ano (1246 pixelů).

Po tomto ověření se už měnila jen dokumentace.

### Zpět/Znovu, objekty, záložky a šipky (stejným způsobem, viděl Claude)

Přidání koule, šipky u posuvníků objektu i projektoru, `Ctrl+Z` a `Ctrl+Y` po krocích, celé tažení posuvníku jako jeden krok, `Ctrl+D`, `Ctrl+G`, přejmenování skupiny tlačítkem a objektu dvojklikem, `Delete` a vrácení, všechny tři záložky, Monster bez materiálu, pruhy na kouli, vstup do kamery z projekčního výstupu. Automatické testy kryjí historii, přidání/duplikaci/mazání, validaci koulí a výběr koule paprskem.

Po přidání záložek se znovu neprocházely kroky A–E převzetí M2.

### Stěny a přepínání materiálů (stejným způsobem, viděl Claude)

Na jedné krychli celý povrch modrý, čelo červené a pravý bok zelený (nové materiály přímo ze seznamů stěn; barvy se liší). Monster mód: přepínač materiálů tlačítkem a klávesami `1`/`2`, šipka ▶ posunula živou rychlost z 0,4 na 0,55 při nezměněné uložené hodnotě a živá hodnota přežila přepnutí na jiný materiál. Automatické testy kryjí šest různých stěn, uložení a načtení, přednost přepsání, odebrání přepsání a odlišné barvy nových materiálů. Klávesy `3`–`9` a ukládání takto nastavené krychle po restartu se v okně neprošly (ukládání kryje test).

### Vzhledy 1–9 (13. 12. 2026)

**Automaticky:** návrat `1 → 2 → 1` u téhož upraveného materiálu, modré čelo beze změny, projekt/čas/přehrávání/fáze/projektor beze změny, posuvník vzhled nepřepíše, Aktualizovat ano, stabilní čísla po smazání, uložení a otevření verze 5, vzhled po smazání materiálu, starší soubor s prázdnými pozicemi beze změny na disku, odmítnutí vadných dat, ukázka `m3-cue`.

**V okně (viděl Claude na snímcích):** ukázka `m3-cue`, smyčka běžela; klávesy `Digit2 → Digit1 → Digit2` měnily jen pravý bok; numerický blok a prázdná pozice nic nezměnily; po tažení posuvníku fungovala klávesa bez dalšího kliknutí; při psaní názvu klávesa vzhled nevyvolala; zachycení do 3, přejmenování, smazání 2, uložení, restart a vyvolání 1 a 3.

**Neověřeno na skutečné české klávesnici.** Klávesy posílal testovací kód jako události Bevy (fyzická `Digit1`/`Digit2`/`Digit3`, napsaný znak `+`/`ě`/`š`), ne hardware. Klávesy 4–9, skutečné držení klávesy a Num Lock nezkoušel nikdo.

- [ ] Na české klávesnici: `Shift` + `+ ě š č ř ž ý á í` v Monster módu vyvolají vzhledy 1–9, držení neopakuje, numerický blok nic nedělá.

### Ukládání úprav do vzhledů (po hlášení uživatele, 13. 12. 2026)

Uživatel zjistil, že úprava modré se při přepnutí 1/2 ztratila, a zvolil: úprava se hned ukládá, společné ve všech vzhledech, rozdílné jen v aktivním. Tím se mění dřívější pravidlo „posuvník vzhled nepřepíše“ (platí jen po **Neukládat** nebo bez vyvolaného vzhledu). V okně (viděl Claude): po otevření `m3-cue` aktivní vzhled 1; šířka modré změněná ve 1 platila i ve 2; šířka boku změněná ve 1 zůstala ve 2 původní. Okno se otevírá maximalizované (ověřeno dotazem na Windows).

### Tři fáze a hraní po skupinách (13. 12. 2026)

**Automaticky** ([crates/core/tests/target.rs](../crates/core/tests/target.rs)): změna skupiny se neprojeví mimo ni ani při sdíleném materiálu; další pohyby posuvníku nevytvářejí materiály; objekt ve skupině; sdílený materiál; výjimky stěn; pozice a vzhled se přepíší jen výslovně; místní kopie se znovu použije; čas, klíče, výběr a projektor beze změny; Zpět projektoru nevrací objekty; shader jen na skupinu; uložení a načtení; starší ukázky. V editoru test, že mazání a klíče jsou mimo fázi 1 nemožné.

**V okně** (viděl Claude; myš a klávesy posílal dočasný testovací kód): pět kroků na `show` – dva klíče skupině a smyčka; `Delete` a `K` ve fázi Projektor bez účinku; posun a přiblížení, stejný obraz v Monsteru; Bubliny jen na skupině, bok zůstal; **Na celé objekty včetně stěn**; pozice 1: uložit → posuvník → klávesa vrátí → Aktualizovat → klávesa vrátí novou; totéž vzhled se `Shift`; šablona z dílny použitá na skupinu a návrat; uložení, ukončení procesu, nové otevření se shodnými daty.

**Neověřeno:** skutečná myš a česká klávesnice, dialogy Uložit jako / Otevřít, **Převzít vzhled z materiálu** a cíl „sdílený materiál“ klikáním (kryjí testy bez okna), přejmenování skupiny a jeho promítnutí do Monsteru očima, menší okno než maximalizované.

- [ ] Pět kroků ze zadání na skutečné klávesnici a myši.

### Vzor na koulích (po hlášení uživatele, 13. 12. 2026)

Koule s materiálem „Přes sestavu“ se otáčela pod nehybným vzorem a bubliny se na ní roztahovaly. Vzor teď na koulích drží vždy na povrchu a bubliny mají pro kouli vlastní výpočet. V okně (viděl Claude): dvě koule s pruhy a bublinami, rychlost efektu 0; po pootočení animací se vzor posunul s koulí, bubliny byly kulaté a bez švů. **Neověřeno:** stoupání bublin na kouli v pohybu očima člověka, vlastní shadery na kouli.

### Shaderová dílna (13. 12. 2026)

**Automaticky** ([crates/core/tests/shader.rs](../crates/core/tests/shader.rs), bez GPU): šablony projdou překladem; chyba ukazuje na řádek autora; cykly a vadné deklarace se odmítnou; neúspěšný překlad nezmění text, náhled ani scénu a starší verzi nejde použít; použití změní jen daný materiál, ne čas, klíče ani projektor; dva materiály se stejným shaderem mají vlastní hodnoty; vestavěný efekt dostane kopii; rozdělení sdíleného materiálu; uložení a načtení; vadný shader v souboru se neotevře; změna rychlosti neskočí.

**V okně** (viděl Claude na snímcích; myš a klávesy posílal dočasný testovací kód, ne hardware): čtyři body ručního testu na `shaderova-dilna` – Duplikovat, šikmé pásy v náhledu, chyba s řádkem, oprava a použití, Monster mód za běhu animace (rozestup 0,3 → 0,77 jen na boku), **Použít jako výchozí**, uložení, ukončení procesu, nové spuštění a otevření v dílně. Navíc: všechny čtyři šablony na grafické kartě, dotaz při odchodu s návrhem, volba u sdíleného materiálu včetně „Jen horní“, návrat do původního pohledu po zahození.

**Neověřeno:** skutečná myš a klávesnice (psaní delšího kódu, schránka, `Tab`), dialog Uložit jako / Otevřít s vlastním shaderem, mapování Přes sestavu u vlastního shaderu, koule s vlastním shaderem, zavření okna křížkem s nepoužitým návrhem, jiná grafická karta.

- [ ] Čtyři body ručního testu ze [SHADEROVA_DILNA.md](SHADEROVA_DILNA.md).

### Pozice materiálu, bubliny a kolečka (13. 12. 2026)

**Automaticky:** přepínání tří pozic jednoho materiálu beze změny času, přehrávání a fáze; posuvník jen do aktivní pozice; uložení a otevření verze 6; smazání nepřečísluje; vzhled sestavy a pozice se nepřepisují; odmítnutí vadných pozic a nových efektů ve starší verzi.

**V okně (viděl Claude na snímcích, klávesy poslané testovacím kódem jako události Bevy):** ukázka `m3-cue`; `ě` a `š` přepnuly modré čelo na bubliny a kolečka, červený bok měl vlastní pozice; klik na prázdnou pozici 4 ji uložil a volba Bubliny se projevila; `Shift+2` vyvolal vzhled; panel Materiál ukazuje pozice a efekt.

**Neověřeno:** skutečná česká klávesnice, pozice 5–9, koule s novými efekty, mapování Přes sestavu u bublin a koleček, uložení a otevření pozic přes dialog (kryje test bez dialogu).

- [ ] Na české klávesnici: `+ ě š č ř ž ý á í` v Monster módu přepínají pozice vybraného materiálu.

### Ruční klíče, přesun klíče a délka klipu (13. 12. 2026, stejným způsobem, viděl Claude)

Šipky upravily pózu bez vzniku klíče; klíč vznikl až tlačítkem. Kosočtverec přetažený ze 3 s na 4 s se přesunul; na obsazený čas 0 s ho aplikace odmítla přesunout. **+5 s** prodloužilo klip, zkracování se zastavilo na 4 s se zprávou. Upozornění na pózu bez klíče se zobrazilo. Tím se ruší dřívější automatické klíčování popsané u starších ověření.

### Zavření okna (křížek)

Hlášení: program nešel zavřít. Zjištěno a opraveno: nativní okno „Uložit jako“ a „Otevřít“ nemělo nadřazené okno (`owner` prázdný), takže se mohlo schovat za hlavní okno, které po dobu dialogu nereaguje. Dialogy teď patří hlavnímu oknu (ověřeno čtením vlastníka okna dialogu). Křížek s neuloženými změnami ukáže dotaz a „Zahodit změny“ program ukončí (ověřeno). Zavření z Monster módu a z kamery projektoru jsem ověřit nestihl. **Není potvrzeno, že šlo o tuto příčinu** – pokud se zavírání ještě někdy zasekne, napiš, v jaké situaci, a co bylo na obrazovce.

### Létání v kameře projektoru (po M2, stejným způsobem)

Kolečko změnilo jen výšku; po zamíření vzhůru a držení obou tlačítek projektor stoupal, po zamíření dolů se šipkou nahoru klesal. Skutečné kolečko a touchpad nezkoušel nikdo.

### Starší ověření (stejným způsobem)

M1 kroky 1–8 (v první verzi), automatické klíčování a řízení kamery projektoru (kroky 9 a 10), skupiny (krok 11). Po přidání M2 se v okně znovu neprocházely.

### Výstup na projektor (29. 12. 2026, bez projektoru, viděl Claude)

Testy `crates/core/tests/align.rs` hrají uživatele, který dotahuje rohy podle předem zvoleného projektoru: přesné body najdou polohu na 2 cm a sedí i nezadané rohy do 1 px, body s chybou 3 px řešení nerozhodí. V běžícím okně dočasný skript ověřil zkušební okno, celou obrazovku (na jediném displeji notebooku, 165 fps), testovací obrazec, tmu, zavření a návrat okna při zmizení displeje, chycení a tažení rohu, šipku o 1 px, `Delete`, Zpět a `Esc`. Druhý displej připojen nebyl.

## Ruční převzetí Scan dílny

Ukázkové fotky jsou v `examples/scan-fotky` (jméno souboru říká pohled, azimut a elevaci).

1. Scan dílna → sada 5 → Přidat fotky 1–5 → Sestavit: figurka, rozměry, odhad přesnosti, okno neztuhne.
2. Přidat fotky 6–8 (45°), jedné změnit azimut, Sestavit: model se změní.
3. Na záložce Maska zamalovat díru, Sestavit: v modelu je vyplněná.
4. Posunout jednu fotku (posun X), Sestavit: model se změní, scéna ne.
5. Použít jako objekt: nový objekt, jde klíčovat, v Monster módu mu jde dát efekt i vlastní shader.
6. Uložit, zavřít, otevřít: stejný model z `meshes/*.glb`, fotky se neobnovují.
7. Otevřít starší projekt verze 10: otevře se, Scan dílna je prázdná.

## Zbývá ověřit člověkem

- [ ] Body A–E převzetí M2 skutečnou myší a vlastním okem: plynulost pruhů a zastavení/rozběh v Monster módu.
- [ ] Čitelnost efektu na skutečných krabicích s projektorem (zatím žádný projektor).
- [ ] Celý postup z [PROJEKTOR.md](PROJEKTOR.md) na skutečném projektoru: nalezení po `Win+P`, obraz přes celou plochu, srovnání rohů, vytažení a vrácení kabelu.
- [ ] Výkon na slabší grafické kartě.
- [ ] Výběr souboru a potvrzení v nativních dialozích Otevřít a Uložit jako, včetně Zrušit a přepsání existujícího souboru.
- [ ] Volby „Uložit a pokračovat“ a „Zahodit změny“; zavření okna křížkem s neuloženými změnami.
- [ ] Pocit z ovládání skutečnou myší a touchpadem (citlivost obletu, posunu, zoomu).
- [ ] Vizuální plynulost přehrávání a smyčky.
- [ ] Pocit z řízení kamery (rychlost pohybu, citlivost myši a kolečka), `Q`/`E` a `Shift`.
- [ ] Menší okno, jiné měřítko Windows (testováno 1600×900 bodů při 125 %) a změna velikosti panelu projektoru.
- [ ] Všechny klávesové zkratky (ověřeny jen mezerník, `F`, `Esc` a `Ctrl+G`).
- [ ] Jiná grafická karta, Linux, macOS.
