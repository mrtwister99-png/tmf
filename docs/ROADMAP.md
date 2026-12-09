# Roadmapa

Etapy vycházejí z [VIZE.md](../VIZE.md).

## M1 – Scéna bez projektoru: implementováno

Čtyři editovatelné kostky, vlastní animace klíči, dvě nezávislé kamery, čistý projekční náhled, uložení a načtení. Co ještě musí potvrdit člověk, je v [TESTOVANI.md](TESTOVANI.md).

### Známá omezení

- Není Zpět/Znovu (undo/redo).
- Kostky nelze přidávat, mazat ani přejmenovat v aplikaci (přejmenovat lze skupiny).
- Skupina nemá vlastní střed ani animaci: otáčí a zvětšuje se každý člen kolem svého středu; nelze otočit či zvětšit sestavu jako celek.
- Skupiny nelze vnořovat a do existující skupiny nelze objekt jen přidat (vytvoří se nová).
- Chybí manipulátor v prostoru; transformace se zadávají posuvníky a čísly.
- V režimu Animace nelze kostku „jen zkusit“ posunout bez zapsání klíče.
- Pohyb projektoru nelze animovat klíči.
- Zamčení základní polohy (zmíněné ve VIZE) není.
- Interpolace je jen lineární, bez rozjezdu/dojezdu a přehrávání tam a zpět.
- Klíč obsahuje celou transformaci; osy nemají samostatné křivky. Klíč nelze přetáhnout na jiný čas (smazat a vložit znovu).
- Rotace mezi dvěma klíči nikdy neudělá víc než 180°.
- Rozlišení projektoru lze změnit jen úpravou souboru.
- Projekční náhled nesimuluje světlo projektoru ani stíny; ukazuje scénu z jeho pohledu s náhledovým osvětlením.
- Nativní souborový dialog není svázaný s hlavním oknem; po dobu jeho zobrazení hlavní okno nereaguje.
- Pole rozhraní mají pevnou šířku panelů; malá okna nebyla zkoušena.
- Není instalátor ani hotový spustitelný balíček.

## M2 – První skutečný VJ efekt

Chybí: shader pruhů nebo vlny ve WGSL, materiál s parametry, přiřazení materiálu objektu či stěně, lokální a společné mapování, první Monster mód.
Zkouška: jeden pruh plynule přejde přes viditelnou hranu a jeho rychlost lze měnit za běhu.
Pozor: dnešní zkosené hrany a náhledové osvětlení bude potřeba u efektu přehodnotit.

## M3 – Příprava show

Chybí: import GLB/glTF modelů, import a editace shaderů s návratem k poslední funkční verzi, knihovna materiálů, cue, sekvence a časová osa show.

## M4 – Fyzická projekce

Chybí: výstup na druhý displej, testovací obrazec, zarovnání podle známých bodů, uložení a ochrana kalibrace.

## M5 – Hraní z placu

Chybí: mapování gamepadu na pojmenované akce, spojité živé parametry, přepínání cue, Blackout, ověření na vystoupení.
