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

Testy jsou v [crates/core/tests/core.rs](../crates/core/tests/core.rs) a běží bez GPU. Pokrývají: interpolaci, rotaci po kratší cestě, krajní časy, objekt bez klíčů, nahrazení klíče, skládání základu a animace, automatický klíč včetně klíče v 0 s, skupiny a společnou úpravu (procenta, posun, klíče, uložení, validace), otevření souboru verze 1, řízení projektoru, kroky 2–7 scénáře nad stavem editoru (včetně uložení a načtení), neúspěšné otevření (poškozený, useknutý, cizí, novější, neplatný a neexistující soubor), validaci hodnot, zákaz zkrácení klipu, smyčku, výběr paprskem a ukázkový soubor.

Vrstva Bevy/egui (`crates/editor`) má jediný test – čtení čísel s desetinnou čárkou. Samotné rozhraní a vykreslování **automatické testy nemají**.

## Ruční akceptační scénář

| # | Postup | Očekávaný výsledek |
|---|---|---|
| 1 | `cargo run` | čtyři bílé kostky ve dvou řadách v obou pohledech |
| 2 | Klik na horní pravou; `Pozice Z = -0.4`, `Rotace Y = 20` | pohne se jen ona; obrys jen v pracovním pohledu |
| 3 | Režim Animace, délka 4. Klíč v 0; v 2 s `Posun X 0.8`, `Rotace Y 45`; ve 4 s vynulovat (klíče vznikají samy) | tři kosočtverce na ose, u kostky „klíčů: 3“ |
| 4 | Přetáhnout na 1 s; zapnout Smyčka a Přehrát | v 1 s posun 0,4 a rotace 22,5°; ve smyčce plynule tam a zpět bez skoku |
| 5 | Během přehrávání oblet, posun, zoom; pak změnit `Pozice X` projektoru | projekční kompozice se při pohybu pracovní kamery nemění; změna projektoru ji změní |
| 6 | Vypnout Náhled animace | kostka přesně v poloze z kroku 2 |
| 7 | Uložit, Nový, Otevřít uložený soubor | stejné rozmístění, klíče, průběh, projektor i smyčka |
| 8 | Otevřít soubor s obsahem `{ poskozeny` | červená chybová zpráva, projekt beze změny |
| 9 | Nový, Animace, čas 5 s, Měřítko – Vše na 2, přehrát | klíče v 0 a 5 s, kostka se plynule zvětšuje |
| 11 | Horní levé dát měřítko 0,5; označit ji i Horní pravou, vytvořit skupinu, Velikost `100`, pak `0` | měřítka 1 a 2, po `0` zpět 0,5 a 1 |
| 10 | Vstoupit do kamery: šipky, tažení myší, obě tlačítka, `Esc` | pohyb a rozhlížení jako ve hře, návrat do editoru |

## Co skutečně proběhlo (9. 12. 2026, Windows 11, RTX 4080 Laptop, Vulkan)

**Automaticky:** `cargo fmt --check`, `cargo check`, `cargo test` (22 testů), `cargo clippy --all-targets` – bez chyb a varování.

**GUI, první vydání:** kroky 1–8 (tehdy ještě s ručním vkládáním každého klíče) prošly v běžícím okně. Nešlo o fyzickou myš a klávesnici: dočasný testovací kód (není v repozitáři) vkládal události přímo do egui a ukládal snímky okna. Ukládání a otevírání se volalo mimo nativní dialog.

**GUI po úpravě panelů, klíčování a kamery** (stejným způsobem): kroky 9 a 10; pouhé kliknutí do číselného pole klíč nevytvoří; rozepsaná hodnota se zapíše do původního času, i když následuje klik na osu; úkrok `Q`/`E` a `Shift` se v okně nezkoušely; tlačítko výchozí polohy projektoru funguje. Kroky 1–8 se v okně znovu neprocházely, jejich logiku (2–7) kryje automatický test. Po zkoušce se změnil už jen text nápovědy ke kameře.

**GUI skupin** (stejným způsobem): krok 11, zaškrtávátka, `Ctrl`+klik v pohledu, `Ctrl+G`, animace celé skupiny posuvníkem a přehrání, přejmenování, rozdělení, otevření staršího souboru verze 1. `Shift`+klik a `Ctrl`+klik v seznamu se v okně nezkoušely.

## Zbývá ověřit člověkem

- [ ] Výběr souboru a potvrzení v nativních dialozích Otevřít a Uložit jako, včetně Zrušit a přepsání existujícího souboru.
- [ ] Volby „Uložit a pokračovat“ a „Zahodit změny“; zavření okna křížkem s neuloženými změnami.
- [ ] Pocit z ovládání skutečnou myší a touchpadem (citlivost obletu, posunu, zoomu).
- [ ] Vizuální plynulost přehrávání a smyčky.
- [ ] Pocit z řízení kamery (rychlost pohybu a citlivost myši), `Q`/`E` a `Shift`.
- [ ] Menší okno, jiné měřítko Windows (testováno 1600×900 bodů při 125 %) a změna velikosti panelu projektoru.
- [ ] Všechny klávesové zkratky (ověřeny jen mezerník, `F`, `Esc` a `Ctrl+G`).
- [ ] Jiná grafická karta, Linux, macOS.
