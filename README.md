# tomo mefekr studio – TMS

Desktopový VJ nástroj v Rustu pro promítání vizuálů na prostorové objekty. Dlouhodobý cíl popisuje [VIZE.md](VIZE.md). Hotové jsou etapy **M1 (scéna bez projektoru)** a **M2 (první VJ efekt)** a z M3 **vzhledy 1–9**.

## Co aplikace umí

- Čtyři samostatné bílé kostky (dvě dole, dvě na nich), výběr v seznamu i kliknutím.
- Přidávání krychlí a koulí, duplikace, mazání a přejmenování objektů i skupin; Zpět a Znovu (`Ctrl+Z`, `Ctrl+Y`).
- Tři záložky pohledů – Pracovní pohled, Projekční výstup, Monster mód – vždy jedna scéna přes celý střed.
- Označení více kostek, pojmenované skupiny a jejich společná úprava; velikost se mění v procentech u každé kostky zvlášť.
- Úprava pozice, rotace (ve stupních) a měřítka každé kostky posuvníky i přesnými čísly.
- Oddělené režimy **Rozmístění** (základní poloha) a **Animace** (póza vůči základu).
- Vlastní animace klíči: klíč vzniká jen na vyžádání (**+ Vložit klíč**), na ose ho lze přetáhnout na jiný čas; nastavitelná a prodloužitelná délka klipu, smazání klíče, přehrávání, pauza, smyčka.
- „Vstup do kamery“: létání projektorem ve směru pohledu šipkami / WASD a myší, kolečkem výška.
- Pracovní pohled s obletem, posunem a přiblížením a čistý náhled virtuálního projektoru se samostatnou kamerou.
- Nový, Otevřít, Uložit, Uložit jako; čitelný verzovaný JSON; poškozený soubor nenahradí otevřený projekt.
- Vestavěné procedurální efekty **Pruhy**, **Bubliny** a **Kolečka**: pojmenované materiály (barvy, rychlost, hustota, šířka/velikost), mapování **Na objektu** nebo **Přes sestavu**, přiřazení kostkám, skupinám i jednotlivým stěnám.
- **9 pozic na každý materiál**: každý materiál si pamatuje až devět vlastních podob (i s různými efekty), v Monster módu přepínaných klávesami nad písmeny (česky `+ ě š č ř ž ý á í`).
- **Vzhledy celé sestavy 1–9**: zachycená podoba všech materiálů najednou, `Shift` + klávesa nad písmeny.
- **Monster mód**: velký projekční obraz, přepínač materiálů a živé posuvníky se šipkami; živé změny se samy neukládají.
- **Shaderová dílna**: vlastní WGSL shader pro materiál s náhledem na kostce a vlastními parametry ([návod](docs/SHADEROVA_DILNA.md)).

Import modelů a souborů se shadery, cue, sekvence, gamepad, výstup na druhý displej a kalibrace projektoru **zatím nejsou** (viz [docs/ROADMAP.md](docs/ROADMAP.md)).

## Požadavky

- Rust **1.97.1** – vybere ho `rustup` automaticky podle [rust-toolchain.toml](rust-toolchain.toml).
- Windows: MSVC build tools (Visual Studio 2022 nebo Build Tools, sada „Desktop development with C++“).
- Grafická karta s podporou Vulkan nebo DirectX 12.
- Internet jen pro první stažení Rust balíčků. Aplikace sama žádnou síť, projektor, gamepad ani externí 3D modely nepotřebuje.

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

## Ukázka efektu (M2)

```powershell
cargo run -- examples/m2-pruhy.tms.json
```

Pruhy běží hned po otevření a v projekčním výstupu pokračují z čela přes hranu na pravý bok. **První živý zásah:** nahoře záložka **Monster mód** → posuvník **Rychlost** stáhněte na nulu a zase nahoru. `Esc` vrací do editoru.

## Ukázka Shaderové dílny

```powershell
cargo run -- examples/shaderova-dilna.tms.json
```

Postup prvního pokusu je v [docs/SHADEROVA_DILNA.md](docs/SHADEROVA_DILNA.md).

## Ukázka vzhledů

```powershell
cargo run -- examples/m3-cue.tms.json
```

Nahoře záložka **Monster mód**, `Mezerník` spustí smyčku. Klávesy nad písmeny (na české klávesnici `+`, `ě`, `š`) přepínají pozice vybraného materiálu: u **Modrého čela** pruhy, bubliny a kolečka, **Červený bok** si zvolte nahoře a má vlastní tři. `Shift` + klávesa vyvolá vzhled celé sestavy **1 · Klid** nebo **2 · Náraz**.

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
| `docs` | [ovládání](docs/OVLADANI.md), [architektura](docs/ARCHITEKTURA.md), [formát projektu](docs/FORMAT_PROJEKTU.md), [testování](docs/TESTOVANI.md), [roadmapa](docs/ROADMAP.md) |
