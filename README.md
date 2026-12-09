# tomo mefekr studio – TMS

Desktopový VJ nástroj v Rustu pro promítání vizuálů na prostorové objekty. Dlouhodobý cíl popisuje [VIZE.md](VIZE.md). Toto je **první vydání (M1): scéna bez projektoru**.

## Co aplikace umí

- Čtyři samostatné bílé kostky (dvě dole, dvě na nich), výběr v seznamu i kliknutím.
- Označení více kostek, pojmenované skupiny a jejich společná úprava; velikost se mění v procentech u každé kostky zvlášť.
- Úprava pozice, rotace (ve stupních) a měřítka každé kostky posuvníky i přesnými čísly.
- Oddělené režimy **Rozmístění** (základní poloha) a **Animace** (póza vůči základu).
- Vlastní animace klíči: úprava v režimu Animace rovnou zapíše klíč (první doplní i klíč v 0 s); nastavitelná délka klipu, časová osa, vložení/nahrazení/smazání klíče, přehrávání, pauza, smyčka.
- „Vstup do kamery“: ruční řízení projektoru šipkami / WASD a myší.
- Pracovní pohled s obletem, posunem a přiblížením a vedle něj čistý náhled virtuálního projektoru se samostatnou kamerou.
- Nový, Otevřít, Uložit, Uložit jako; čitelný verzovaný JSON; poškozený soubor nenahradí otevřený projekt.

Shadery, materiály, Monster mód, cue, gamepad, výstup na druhý displej a kalibrace projektoru **zatím nejsou** (viz [docs/ROADMAP.md](docs/ROADMAP.md)).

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

## Ukázkový projekt

[examples/ukazka.tms.json](examples/ukazka.tms.json) – čtyři kostky a čtyřsekundová smyčka horní pravé. Otevřete ho tlačítkem **Otevřít…** (dialog začíná ve složce `examples`) a přepněte na režim **Animace**, nebo přímo:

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
| `crates/core` | data projektu, časová osa, stav editace, soubor, výběr paprskem – bez GPU |
| `crates/editor` | desktopová aplikace (Bevy + egui) |
| `examples` | ukázkový projekt |
| `docs` | [ovládání](docs/OVLADANI.md), [architektura](docs/ARCHITEKTURA.md), [formát projektu](docs/FORMAT_PROJEKTU.md), [testování](docs/TESTOVANI.md), [roadmapa](docs/ROADMAP.md) |
