# tomo mefekr studio – TMS

## Vize

TMS je desktopový VJ nástroj v Rustu pro promítání animovaných vizuálů na skutečné prostorové objekty. Autor si doma připraví digitální kopii scény, materiály, animace a sekvence. Na místě srovná obraz projektoru s fyzickými objekty a během vystoupení živě ovládá vybrané parametry efektů. Dlouhodobým cílem je umět hrát přímo z prostoru mezi lidmi pomocí bezdrátového gamepadu.

Projekt musí být od začátku použitelný i bez projektoru. Monitor zobrazuje jak pracovní pohled na scénu, tak čistý náhled toho, co by vysílal projektor.

## Referenční scéna: čtyři bílé kostky

První fyzickou scénu tvoří čtyři bílé krabice: dvě dole vedle sebe, dvě nahoře na nich. Projektor se na sestavu dívá mírně ze strany, aby světlo zasáhlo čela i viditelné boční stěny a obraz mohl přetékat přes hrany.

Sestava „dvě dole, dvě nahoře“ je pouze výchozí rozložení, nikoliv omezení editoru. Každá kostka je samostatný objekt. Lze ji libovolně posunout, otočit a změnit její měřítko nezávisle na ostatních. Uživatel může například horní pravou kostku posunout dozadu a pootočit. Později půjde místo základních těles importovat vlastní modely ve formátu GLB/glTF.

Typický vizuál: barevná vlna přejede z čela jedné kostky přes její hranu na bok a pokračuje přes sousední kostku. Jiný vzhled naopak rozehraje každou kostku samostatně. Obě varianty jsou záměrné a uživatel si mezi nimi může vybrat.

## 1. Scéna a animace

Editor scény slouží k vytvoření digitální sestavy a k jednoduché animaci. Není cílem nahradit celý 3D modelovací program. Důležité je, aby šlo rychle připravit scénu a přesně zadat pohyb.

- Pracovní plocha obsahuje prostorový náhled, seznam objektů, vlastnosti výběru a animační časovou osu.
- Objekt lze vybrat kliknutím v náhledu nebo jménem v seznamu. Výběr musí být viditelný v obou místech.
- Polohu, rotaci a měřítko lze měnit po jednotlivých osách. Číselné zadávání je nutné kvůli přesnosti; přímá manipulace myší je žádoucí kvůli rychlosti.
- Objekt lze animovat pomocí klíčových snímků. Uživatel určí délku klipu v sekundách, nastaví čas, upraví transformaci a vloží klíč. Pohyb mezi klíči dopočítá aplikace.
- Časovou osu lze přehrát, pozastavit, přetáčet tažením a přehrávat ve smyčce. Každý objekt má vlastní klíče; animace jedné kostky nesmí měnit ostatní.
- Později lze přidat plynulý rozjezd a dojezd, přehrávání tam a zpět a další typy stop.

### Fyzická poloha není totéž co animace

TMS rozlišuje tři různé úpravy:

1. **Základní poloha objektu** popisuje, kde stojí skutečná krabice. Po zarovnání ji lze zamknout.
2. **Animační transformace** je pohyb vůči základní poloze. Slouží k tvorbě a náhledu virtuální animace. Vypnutí animace musí vrátit objekt přesně do základní polohy.
3. **Pohyb materiálu** mění obraz na povrchu, nikoliv polohu krabice. To je běžný způsob animace při promítání na nehybnou sestavu.

V editoru musí být patrné, zda uživatel staví scénu, nebo vytváří klíč animace. V budoucím režimu fyzického mappingu musí jít ponechat cílovou geometrii pevnou, i když se promítaný obsah pohybuje. Animace virtuální kostky sama o sobě nepohne fyzickou krabicí.

## 2. Projektor a mapping

Projektor má vlastní kameru, nezávislou na pracovní kameře editoru. Uživatel si může scénu v editoru obletět, aniž by změnil projekční výstup.

- Už bez hardwaru lze upravit pozici, natočení a zorný úhel virtuálního projektoru.
- Čistý náhled projektoru neobsahuje mřížku editoru, zvýraznění výběru, osy ani ovládací prvky. Zachovává poměr stran výstupu.
- Později přibude výstup na druhý displej, testovací obrazec, jemné zarovnání podle známých bodů a uložení kalibrace.
- Jednomu projektoru odpovídá jeden pohled. Efekt může navazovat přes hranu na viditelnou stěnu, ale jediný projektor nemůže osvítit stranu zakrytou jiným objektem.

## 3. VJ část: shadery, materiály a show

**Shader** je předpis efektu, například pruhy nebo vlna. Uživatel bude moci shader vytvořit, importovat a upravit. Preferovaným jazykem uživatelských shaderů je WGSL. Pokud nová úprava neprojde kompilací, editor zobrazí chybu a výstup dál používá poslední funkční verzi.

**Materiál** je uložená varianta shaderu s konkrétními hodnotami. Z jednoho shaderu mohou vzniknout pomalé široké pruhy i úzké rychlé pruhy, aniž by bylo nutné duplikovat jeho kód. Materiál půjde přiřadit celé kostce nebo vybrané stěně, posunout, natočit a roztáhnout.

Efekt má podporovat dva způsoby umístění: lokálně na objektu, nebo ve společných souřadnicích sestavy. Druhá možnost umožní, aby vlna navazovala na sousedních plochách, místo aby na každé stěně začínala znovu.

**Cue** je vyvolatelný vzhled scény: přiřazení materiálů, jejich parametry a případně odkaz na animační klip. **Sekvence** řadí cue na časovou osu show. Uživatel si tak připraví například pět různých vzhledů, spustí je za sebou nebo během hraní přejde ručně na konkrétní cue. Časová osa show řídí pořadí vzhledů; animační osa objektu řídí pohyb uvnitř klipu. Nejde o jednu a tutéž věc.

### Monster mód

Monster mód je režim pro živé hraní, ne druhý editor shaderů. Po výběru aktivního efektu zobrazí pouze ovládací prvky, které autor označil pro živé použití. Každý má čitelný název, rozsah a výchozí hodnotu. U jednoho efektu to mohou být rychlost a šířka pruhů, u jiného hustota a intenzita. Ostatní interní hodnoty zůstanou skryté.

Živá změna upravuje aktivní instanci materiálu. Uložený preset se nepřepíše, dokud uživatel změnu výslovně neuloží. Součástí živého ovládání bude také Blackout: obraz zčerná, ale čas show běží dál.

## Budoucí bezdrátové ovládání

Cílem je přiřadit tlačítka a páčky Bluetooth gamepadu, například ovladače pro PlayStation, k akcím jako další cue, předchozí cue, Blackout nebo změna konkrétního živého parametru. Myš, klávesnice a později gamepad mají ovládat stejné pojmenované akce. Gamepad není podmínkou pro vývoj ani používání první verze.

## Etapy

- **M1 – Scéna bez projektoru:** čtyři samostatně editovatelné kostky, vlastní krátká animace pohybu a rotace, dvě nezávislé kamery, čistý projekční náhled, uložení a načtení projektu.
- **M2 – První skutečný VJ efekt:** shader pruhů nebo vlny, lokální a společné mapování, přiřazení materiálu a první Monster mód. Praktický test: jeden pruh plynule přejde přes viditelnou hranu a jeho rychlost lze měnit za běhu.
- **M3 – Příprava show:** import vlastních modelů a shaderů, editace shaderů s bezpečným návratem k poslední funkční verzi, knihovna materiálů, cue a sekvence.
- **M4 – Fyzická projekce:** samostatný výstup, kalibrační obrazec, doladění na skutečných krabicích a ochrana kalibrace před nechtěnou změnou.
- **M5 – Hraní z placu:** mapování gamepadu, živé přepínání a ověření při skutečném vystoupení.

První vydání má splnit M1, nikoliv napůl implementovat všech pět etap. Projekt nelze považovat za použitelný, pokud uživatel dokáže přehrát pouze předem napsané demo, ale nedokáže si pohyb sám vytvořit, uložit a znovu otevřít.
