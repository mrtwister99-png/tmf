# Architektura (M1 a M2)

## Dvě vrstvy

```
crates/core   (glam, serde)          crates/editor   (Bevy, bevy_egui, rfd)
  project.rs  data + validace + I/O    main.rs      sestavení aplikace
  material.rs efekty, materiály, stěny actions.rs   pojmenované akce, dialogy, přehrávání
  timeline.rs klíče a interpolace      effect.rs    napojení materiálů na GPU
  stripes.wesl (editor) shader         material_ui.rs panel Materiál a Monster mód
  session.rs  stav editace             scene.rs     entity, kamery, světla, pomůcky
  math.rs     transformace             ui.rs        panely egui
  camera.rs   orbit, projektor, paprsek audio.rs     zachycení zvuku (cpal)
  audio.rs    rozbor hudby (FFT, beat)
```

`core` nezná Bevy ani GPU, takže jeho chování lze testovat bez okna.

## Zdroj pravdy

Jediný zdroj pravdy je `tms_core::Session`:

- `session.project: Project` – všechno, co se ukládá, včetně skupin a materiálů.
- Stav editoru, který se **neukládá**: výběr (seznam ID), rozpracovaná skupinová úprava, režim, náhled zap/vyp, aktuální čas, přehrávání, cesta k souboru, živé hodnoty parametrů a fáze efektů.

Pracovní kamera (`Orbit`) a stavová zpráva jsou v editorovém resource `Editor`.

Entity Bevy jsou jen **obraz** těchto dat. Systém `scene::sync_objects` každý snímek vytvoří/zruší entity podle `project.objects` a nastaví jim `Transform` z `Session::displayed_pose`. Z entit se nikdy nic nečte zpět. Vazbou je komponenta `SceneObject(String)` se stabilním ID z projektu; `Entity` ID enginu se nikam neukládá. Výběr kliknutím se počítá z dat (paprsek × orientovaný kvádr v `camera.rs`), ne z entit.

Neuložené změny se poznají porovnáním `project` s kopií z posledního uložení/otevření, takže vrácení hodnoty zpět příznak zase zruší.

## Vlastní shadery

`core::shader` čte deklarace `//!`, obalí autorovu funkci `shade` do čistého WGSL modulu (bez importů) a zkontroluje ho přes `naga`; do grafické karty jde doslova zkontrolovaný text. `core::Draft` drží text, poslední funkční překlad a hodnoty; `Session::apply_draft` je jediná cesta z dílny do scény a odmítne ji, když se text od překladu liší. Projekt ukládá jen ověřený zdroj (`Project::shaders`).

V editoru (`custom.rs`) je `CustomMaterial`, který v `specialize` dosadí shader podle klíče. Každý vlastní shader na objektu je samostatná vrstva téhož meshe: uniform nese pro každou stěnu, zda jí patří, ostatní stěny vrstva zahodí (`discard`). Stejně je zahodí i základní `stripes.wesl` (mapování 3). Náhled dílny je táž vrstva na vrstvě vykreslování 2 se samostatnou kamerou.

## Hudba

`core::audio` je čistý výpočet: Hannovo okno, vlastní FFT (2048 vzorků, bez další závislosti), pásma s obálkami a normalizací podle klouzavého maxima, detekce kicku a odhad tempa s plynule dorovnávanou fází. Vstup dává jen proud vzorků v mono, takže celý rozbor jde zkoušet testy bez zvukovky.

V editoru (`audio.rs`) otevírá `cpal` vstup zvukovky nebo loopback výstupu. Obsluha zvukové karty běží v cizím vlákně a nesmí nic počkat, takže jen sloučí kanály a odloží vzorky do fronty; `Audio::step` je jednou za snímek vybere, spočítá rozbor a výsledek uloží. Do shaderů jde stav jako `audio` v uniformu `CustomUniform`, obal v `core::shader` ho rozbalí do `Surface` (pořadí polí musí sedět na obou stranách). Podrobně v [HUDBA.md](HUDBA.md).

## Živé jízdy

`core::ride` drží nahrávku jednoho cíle jako seznam zásahů s časy (`Change`), ne jako kopie materiálů, takže zůstává malá a v souboru čitelná. Zapisuje ji `Editor::change_target`, kudy tečou všechny zásahy panelu i kláves: porovná materiál před a po a rozdíl uloží (`ride_diff`). Tah posuvníkem přepisuje poslední zásah v témže okamžiku, aby jich nebyly tisíce.

Dvě pravidla drží jízdu oddělenou od úprav projektu: po dobu nahrávání a přehrávání se nezapisuje historie (`commit_history` se vrací prázdná), takže celá jízda je jeden krok Zpět, a `Running::baseline` nese podobu ovládaného materiálu z doby před nahráváním – zastavení smyčky ji vrátí. Smyčky běží v `tick_rides`, nezávisle na animační ose, stejně jako fáze efektů.

## Scan dílna

`tms_core::scan` je čistý výpočet: maska (`segment`), rekonstrukce průnikem siluet (`pipeline`, rayon) a soubory (`export`). Algoritmus je port z projektu grokko, zobecněný na libovolný azimut a elevaci. Povrch se na rozdíl od předlohy nebere z obsazených voxelů, ale z podepsaných vzdáleností od obrysů (bez schodů); azimut 0 je zepředu, 90 z levé strany diváka, při pohledu shora je předek ve fotce dole.

Stejně jako u shaderů platí tři stavy: fotky a nastavení v `ScanDraft`, náhled (poslední úspěšný mesh) a scéna. Do scény vede jen `Session::apply_scan` / `replace_mesh`, které odmítnou zastaralý náhled. Geometrie modelů žije v `Session` mimo `Project` (kvůli Zpět se nemaže) a zapisuje se do `.glb` dřív než projekt. Výpočet i načítání fotek běží na vlastním vlákně.

## Fáze a cíle

`View::Work` / `Projector` / `Monster` jsou fáze; dílna (`View::Workshop`) je nástroj, který si pamatuje, odkud se přišlo. `actions::allowed` propouští akce měnící scénu jen ve fázi Scéna a animace a projektor jen ve fázi Projektor (hlídá to i test). `Session::undo_projector` vrací jen kroky, které měnily výhradně projektor.

`core::target::Target` (skupina / objekt / sdílený materiál) je výběr Monster módu, nezávislý na výběru ve scéně. `Session::isolate` zajistí, že skupina či objekt má materiál, který nepoužívá nic mimo cíl ani žádná výslovně přiřazená stěna; kopii vytvoří jen tehdy, když je potřeba, označí ji `Material::local` a příště ji použije znovu. Panel volá `isolate` až ve chvíli skutečné změny. `apply_draft_to` dělá totéž pro shader z dílny.

## Pozice materiálu a vzhledy

`Material::presets` drží až 9 podob, `look::Look` (v `Project::looks`) kopii použitých materiálů a přiřazení. Do obou zapisuje jen výslovná akce (`save_preset`, `capture_look`, `update_look`); posuvníky mění materiály scény. `preset_modified` a `look_modified` říkají panelu, že se živý stav liší. Přepnutí samo není neuložená změna ani krok Zpět, pokud se dá k přepsanému stavu vrátit z uložených pozic či vzhledů; jinak krok Zpět vznikne.

Klávesy čte `looks_ui::look_keys` z `ButtonInput<KeyCode>` (`Digit1`–`Digit9`), tedy podle fyzické polohy, a řadí stejnou akci jako tlačítko: `Action::RecallPreset`, se Shiftem `Action::RecallLook`.

## Výstup na projektor a srovnání

`output::sync` každý snímek srovná požadavek (`Output::wanted`) se seznamem displejů z Bevy a podle toho otevře nebo zavře druhé okno. To jen kreslí texturu projektorové kamery vlastním egui kontextem (`OutputPass`), takže náhled a projektor nemohou ukazovat něco jiného. Okno na odpojeném displeji se zavírá, jinak by ho Windows přesunuly přes editor. Displej s oknem editoru zvolit nejde.

`core::align` hledá projektor z dvojic bod modelu – místo v obraze Levenbergovou–Marquardtovou metodou. Neznámé jsou poloha, natočení, zorný úhel a svislý posun objektivu; slabá vazba na výchozí stav drží řešení, dokud je bodů málo. Tvrdost bodů se zvyšuje postupně a zkouší se víc začátků kvůli místním minimům. Body se počítají ze základní polohy, proto se při srovnávání vypíná náhled animace. Změní-li projektor něco jiného (posuvník, Zpět), `Alignment::follow` posune body s obrazem.

Posun objektivu (`Projector::lens_shift`) je v matici kamery (`ShiftedPerspective`), v paprsku (`projector_ray`) i v `project_point`; tyto tři musí zůstat ve shodě.

## Kam se připojí další etapy

- **Další efekty a vstupy shaderu:** vestavěný efekt je varianta `Effect` s tabulkou parametrů a větev v `stripes.wesl`; textury pro vlastní shadery znamenají rozšířit obal v `core::shader` a uniform v `custom.rs` – stejně jako to udělala hudba.
- **Vstupní akce a gamepad (M5):** `actions::Action` je seznam pojmenovaných akcí a `Editor::queue` jejich vstup; tlačítka i klávesy ho už používají. Gamepad bude jen další zdroj. Spojité živé parametry se mění přes `Session::set_live`; gamepad je může volat stejně jako posuvníky.
- **Více projektorů:** `output.rs` počítá s jedním oknem a jednou projektorovou kamerou.
