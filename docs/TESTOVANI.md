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

Testy jsou v [crates/core/tests/core.rs](../crates/core/tests/core.rs) a běží bez GPU. Pokrývají: interpolaci, rotaci po kratší cestě, krajní časy, objekt bez klíčů, nahrazení klíče, skládání základu a animace, kroky 2–7 scénáře nad stavem editoru (včetně uložení a načtení), neúspěšné otevření (poškozený, useknutý, cizí, novější, neplatný a neexistující soubor), validaci hodnot, zákaz zkrácení klipu, smyčku, výběr paprskem a ukázkový soubor.

Vrstva Bevy/egui (`crates/editor`) má jediný test – čtení čísel s desetinnou čárkou. Samotné rozhraní a vykreslování **automatické testy nemají**.

## Ruční akceptační scénář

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

## Co skutečně proběhlo (9. 12. 2026, Windows 11, RTX 4080 Laptop, Vulkan)

**Automaticky:** `cargo fmt --check`, `cargo check`, `cargo test` (15 testů), `cargo clippy --all-targets` – bez chyb a varování.

**GUI scénář:** kroky 1–8 prošly v běžícím okně. Nešlo ale o fyzickou myš a klávesnici: dočasný testovací kód (není v repozitáři) vkládal události ukazatele a kláves přímo do egui a ukládal snímky okna. Odchylky od tabulky:

- Uložení a otevření v krocích 7 a 8 se zavolalo přímo z testovacího kódu, **mimo nativní souborový dialog**.
- Plynulost smyčky na hranici ověřuje automatický test hodnot, ne lidské oko.

Navíc ověřeno stejným způsobem: odmítnutí zkrácení klipu, vložení klíče hned po napsání hodnoty bez Enteru, smazání klíče, dotaz na neuložené změny a tlačítko Zrušit, otevření ukázkového souboru. Nativní okno „Uložit jako“ se otevře. Finální sestavení s argumentem ukázky se spustilo a po požadavku na zavření skončilo s kódem 0.

Po tomto scénáři se ještě upravily popisky tlačítek klíčů, šířka panelu projektoru, zadní světlo, text chyby syntaxe, výchozí složka dialogu a dotaz i při póze bez klíče a přibyla podpora desetinné čárky (ověřená jen jednotkovým testem). Po úpravách proběhly automatické kontroly a kontrolní snímek okna (bez posledního přesměrování zadního světla); celý GUI scénář se neopakoval.

## Zbývá ověřit člověkem

- [ ] Výběr souboru a potvrzení v nativních dialozích Otevřít a Uložit jako, včetně Zrušit a přepsání existujícího souboru.
- [ ] Volby „Uložit a pokračovat“ a „Zahodit změny“; zavření okna křížkem s neuloženými změnami.
- [ ] Pocit z ovládání skutečnou myší a touchpadem (citlivost obletu, posunu, zoomu).
- [ ] Vizuální plynulost přehrávání a smyčky.
- [ ] Menší okno, jiné měřítko Windows (testováno 1600×900 bodů při 125 %) a změna velikosti panelu projektoru.
- [ ] Všechny klávesové zkratky (ověřeny jen mezerník a `F`).
- [ ] Jiná grafická karta, Linux, macOS.
