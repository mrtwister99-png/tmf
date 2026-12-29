# Roadmapa

Etapy vycházejí z [VIZE.md](../VIZE.md).

## M1 – Scéna bez projektoru: implementováno

Cestu „klíče na dvou objektech → uložit → zavřít → otevřít → přehrát“ potvrdil uživatel.

Čtyři editovatelné kostky, vlastní animace klíči, dvě nezávislé kamery, čistý projekční náhled, uložení a načtení. Co ještě musí potvrdit člověk, je v [TESTOVANI.md](TESTOVANI.md).

### Známá omezení

- Historie Zpět drží celé kopie projektu; nemá popisky kroků.
- Přidat lze jen krychli a kouli; kopie a nové objekty se mohou překrývat s jinými (umísťují se jen podle osy X).
- Skupina nemá vlastní střed ani animaci: otáčí a zvětšuje se každý člen kolem svého středu; nelze otočit či zvětšit sestavu jako celek.
- Skupiny nelze vnořovat a do existující skupiny nelze objekt jen přidat (vytvoří se nová).
- Chybí manipulátor v prostoru; transformace se zadávají posuvníky a čísly.
- Rozpracovaná póza bez klíče se neukládá a po zavření zaniká.
- Pohyb projektoru nelze animovat klíči.
- Pracovní pohled a projekční výstup nelze vidět současně (jsou to záložky).
- Zamčení základní polohy (zmíněné ve VIZE) není.
- Interpolace je jen lineární, bez rozjezdu/dojezdu a přehrávání tam a zpět.
- Klíč obsahuje celou transformaci; osy nemají samostatné křivky. Na ose nelze vybrat a posunout víc klíčů v různých časech najednou.
- Rotace mezi dvěma klíči nikdy neudělá víc než 180°.
- Rozlišení projektoru se převezme z připojeného displeje; jinak ho lze změnit jen úpravou souboru.
- Projekční náhled nesimuluje světlo projektoru ani stíny; ukazuje scénu z jeho pohledu s náhledovým osvětlením.
- Nativní souborový dialog je modální k hlavnímu oknu (leží nad ním), ale po dobu jeho zobrazení se okno nepřekresluje a nereaguje, tedy ani na křížek. Dialog běží na hlavním vlákně; neblokující varianta chybí.
- Pole rozhraní mají pevnou šířku panelů; malá okna nebyla zkoušena.
- Není instalátor ani hotový spustitelný balíček.

## M2 – První skutečný VJ efekt: implementováno

Pruhy, materiály s parametry, mapování na objektu a přes sestavu, přiřazení kostkám a stěnám, Monster mód. Ruční převzetí člověkem zbývá (viz [TESTOVANI.md](TESTOVANI.md)).

### Omezení M2

- Jediný efekt; směr pruhů je pevný (nelze natočit, posunout ani roztáhnout, jak popisuje VIZE).
- Stěnu lze vybrat jen v seznamu, ne kliknutím na plochu.
- Monster mód ovládá jeden materiál naráz; pro jiný se vraťte do editoru.
- Živé změny nelze odeslat zpět jako novou kopii; jen potvrdit nebo zahodit. Zaniknou bez dotazu při zavření.
- Tma (`B`) platí jen pro výstup na projektor.
- Efekt nezohledňuje, co projektor skutečně vidí, nad rámec běžného zakrytí v jeho pohledu; jas a gama projektoru se neřeší.
- Mezi sousedními kostkami je 4cm mezera s viditelnou boční stěnou.

## M3 – Příprava show: hotové jsou vzhledy

Devět pozic na každý materiál (efekty Pruhy, Bubliny, Kolečka) a devět vzhledů celé sestavy s přepínáním klávesami je hotových (ruční ověření viz [TESTOVANI.md](TESTOVANI.md)). Omezení: přechod je jen okamžitý střih; vzhled neodkazuje na animační klip; nelze zamknout vzhled proti nechtěné úpravě při hraní (jen tlačítkem Neukládat); pozice nelze přesouvat.



Hotová je Shaderová dílna (vlastní WGSL uložený v projektu, poslední funkční verze při chybě). Chybí: import GLB/glTF modelů, import shaderů ze souborů, textury a cykly v shaderech, knihovna materiálů, sekvence a časová osa show.

## Scan dílna: implementováno

3D model z fotek (visual hull), formát 11. Omezení: z obrysů nevzniknou prohlubně, barvy vrcholů jsou jen v náhledu dílny a exportu (ve scéně je sken bílý, dokud nedostane materiál), fotky a masky se neukládají, fotky nejde řadit tažením.

## M4 – Fyzická projekce

Hotovo: výstup na druhý displej, testovací obrazec, tma, srovnání podle rohů a uložení kalibrace v projektu ([návod](PROJEKTOR.md)). **Na skutečném projektoru zatím nevyzkoušeno.**

Chybí: zámek kalibrace, přenos kalibrace mezi projekty, více projektorů, dopočet vodorovného posunu a zkreslení objektivu, jas a gama. Umístěné body se neukládají, jen výsledek.

## M5 – Hraní z placu

Chybí: mapování gamepadu na pojmenované akce, spojité živé parametry, přepínání cue, ověření na vystoupení.
