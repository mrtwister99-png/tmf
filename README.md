# tomo mefekr studio – TMS

Desktopový VJ nástroj v Rustu pro promítání vizuálů na prostorové objekty. Dlouhodobý cíl popisuje [VIZE.md](VIZE.md). Práce s ním má tři fáze: **Scéna a animace** → **Projektor** (virtuální záběr) → **Monster mód** (živé hraní po skupinách). Shaderová dílna je nástroj vedle nich.

## Co aplikace umí

- Čtyři samostatné bílé kostky (dvě dole, dvě na nich), výběr v seznamu i kliknutím.
- Přidávání krychlí a koulí, duplikace, mazání a přejmenování objektů i skupin; Zpět a Znovu (`Ctrl+Z`, `Ctrl+Y`).
- Tři fáze, každá s vlastním rozhraním a vlastními klávesami; mimo fázi Scéna a animace nejde omylem smazat objekt ani vložit klíč.
- Označení více kostek, pojmenované skupiny a jejich společná úprava; velikost se mění v procentech u každé kostky zvlášť.
- Úprava pozice, rotace (ve stupních) a měřítka každé kostky posuvníky i přesnými čísly.
- Oddělené režimy **Rozmístění** (základní poloha) a **Animace** (póza vůči základu).
- Vlastní animace klíči: klíč vzniká jen na vyžádání (**+ Vložit klíč**), na ose ho lze přetáhnout na jiný čas; nastavitelná a prodloužitelná délka klipu, smazání klíče, přehrávání, pauza, smyčka.
- „Vstup do kamery“: létání projektorem ve směru pohledu šipkami / WASD a myší, kolečkem výška.
- Pracovní pohled s obletem, posunem a přiblížením a čistý náhled virtuálního projektoru se samostatnou kamerou.
- Nový, Otevřít, Uložit, Uložit jako; čitelný verzovaný JSON; poškozený soubor nenahradí otevřený projekt.
- Vestavěné procedurální efekty **Pruhy**, **Bubliny** a **Kolečka**: pojmenované materiály (barvy, rychlost, hustota, šířka/velikost), mapování **Na objektu** nebo **Přes sestavu**, přiřazení kostkám, skupinám i jednotlivým stěnám.
- **9 pozic na každý materiál** a **9 vzhledů celé sestavy**: klávesy nad písmeny (česky `+ ě š č ř ž ý á í`) vyvolávají, se `Shift` vzhledy. Přepíše je jen výslovné **Uložit** / **Aktualizovat**.
- **Projektor**: poloha, směr pohledu a velikost záběru virtuálního projektoru; Monster mód ukazuje přesně tentýž obraz.
- **Skutečný projektor**: program ho najde, pustí na něj obraz přes celou plochu a srovná ho na krabice dotažením rohů; testovací obrazec, tma klávesou `B` ([návod](docs/PROJEKTOR.md)).
- **Monster mód**: vlevo **cíl** (skupina, objekt, nebo sdílený materiál), vpravo **materiál / efekt**. Skupina si vytvoří vlastní kopii materiálu až při první změně; ostatní objekty a stěny s vlastním materiálem zůstanou.
- **Shaderová dílna**: vlastní WGSL shader pro materiál s náhledem na kostce a vlastními parametry ([návod](docs/SHADEROVA_DILNA.md)).
- **Reakce na hudbu**: poslech zvuku z počítače nebo ze zvukovky, pásma, kick a tempo; shadery dostanou hudbu ve struktuře `Surface` ([návod](docs/HUDBA.md)).
- **Pult pro hraní**: `F1`–`F8` přepínají skupinu, `Shift+F1`–`Shift+F8` efekt, `R` nahraje živou jízdu na cíli a `P` ji pustí ve smyčce, zatímco hrajete jinde.

Import modelů a souborů se shadery, cue, sekvence, gamepad a prolínání více projektorů **zatím nejsou** (viz [docs/ROADMAP.md](docs/ROADMAP.md)).

## Požadavky

- Rust **1.97.1** – vybere ho `rustup` automaticky podle [rust-toolchain.toml](rust-toolchain.toml).
- Windows: MSVC build tools (Visual Studio 2022 nebo Build Tools, sada „Desktop development with C++“).
- Grafická karta s podporou Vulkan nebo DirectX 12.
- Internet jen pro první stažení Rust balíčků. Aplikace sama síť, projektor ani externí 3D modely nepotřebuje.

Ověřeno pouze na Windows 11 (NVIDIA RTX 4080 Laptop, Vulkan). Linux a macOS nikdo nezkoušel.

Hlavní závislosti: Bevy 0.20.1, bevy_egui 0.43.1 (egui 0.36), rfd 0.18. Přesné verze drží `Cargo.lock`.

## Spuštění

V kořeni repozitáře:

```powershell
cargo run
```

První sestavení trvá několik minut (Bevy), další jsou rychlé. Plynulejší optimalizované sestavení:

```powershell
cargo run --release
```

## Ukázka show

```powershell
cargo run -- examples/show.tms.json
```

Tři kostky: **Horní kostky** (skupina dvou) a jedna mimo; všechny mají stejný základní materiál a jedna horní má barevný bok. **Od skupiny k první živé změně:**

1. Nahoře **3 · Monster mód**.
2. Vlevo pod **CÍL** klikněte na **Horní kostky (2)**.
3. Vpravo u **Efekt** klikněte na **Bubliny**.
4. Táhněte posuvník **Rychlost**. Reagují jen horní kostky; spodní a barevný bok zůstanou.

`Mezerník` spouští animaci (nejdřív ji připravte ve fázi 1: označte skupinu, **Animace**, vložte klíč v čase 0 a druhý s jiným otočením).

## Ukázka efektu (M2)

```powershell
cargo run -- examples/m2-pruhy.tms.json
```

Pruhy běží hned po otevření a v projekčním výstupu pokračují z čela přes hranu na pravý bok. **První živý zásah:** **3 · Monster mód** → posuvník **Rychlost** stáhněte na nulu a zase nahoru. `Esc` vrací do scény.

## Ukázka Shaderové dílny

```powershell
cargo run -- examples/shaderova-dilna.tms.json
```

Postup prvního pokusu je v [docs/SHADEROVA_DILNA.md](docs/SHADEROVA_DILNA.md).

## Ukázka vzhledů

```powershell
cargo run -- examples/m3-cue.tms.json
```

Nahoře **3 · Monster mód**, `Mezerník` spustí smyčku. Vlevo vyberte pod **Sdílený materiál** **Modré čelo** a klávesami nad písmeny (`+`, `ě`, `š`) přepínejte jeho pozice; **Červený bok** má vlastní tři. `Shift` + klávesa vyvolá vzhled celé sestavy **1 · Klid** nebo **2 · Náraz**.

## Ukázkový projekt s animací

[examples/ukazka.tms.json](examples/ukazka.tms.json) (formát verze 2, bez materiálů) – čtyři kostky a čtyřsekundová smyčka horní pravé. Otevřete ho tlačítkem **Otevřít…** (dialog začíná ve složce `examples`) a přepněte na režim **Animace**, nebo přímo:

```powershell
cargo run -- examples/ukazka.tms.json
```

## Testy a kontroly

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

## Struktura

| Cesta | Obsah |
|---|---|
| `crates/core` | data projektu, materiály, časová osa, stav editace, soubor, výběr paprskem – bez GPU |
| `crates/editor` | desktopová aplikace (Bevy + egui) a shader `stripes.wesl` |
| `examples` | ukázkové projekty |
| `docs` | [ovládání](docs/OVLADANI.md), [architektura](docs/ARCHITEKTURA.md), [formát projektu](docs/FORMAT_PROJEKTU.md), [testování](docs/TESTOVANI.md), [projektor](docs/PROJEKTOR.md), [hudba](docs/HUDBA.md), [roadmapa](docs/ROADMAP.md) |
