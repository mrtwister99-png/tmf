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
  camera.rs   orbit, projektor, paprsek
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

## Pozice materiálu

`Material::presets` drží až 9 podob (`Preset`), `Material::preset` říká, do které se ukládá. `Session::sync_presets` (z `commit_history`) zapisuje současnou podobu jen do té jedné. `recall_preset` a `save_preset` odpojí aktivní vzhled sestavy; `recall_look` naopak nastaví `preset = None`, takže se cíle ukládání nepřekrývají. Vzhledy sestavy kopie materiálů pozice nenesou.

## Vzhledy

`look::Look` = pozice, název, **vlastní kopie použitých materiálů** s tehdejšími hodnotami a přiřazení objektům a stěnám; ukládá se v `Project::looks`. Vyvolání (`Session::recall_look`) zapíše materiály a přiřazení vzhledu do scény a nastaví `active`; renderování čte jen scénu. `Session::sync_look` (volá ho `commit_history`, tedy editor po puštění myši a kláves) porovná scénu s aktivním vzhledem, uloží do něj rozdíl a přes `Look::follow` ho přenese i do vzhledů, které měly stejnou hodnotu. Zachycení aktivní vzhled nenastavuje. Historie Zpět nese s projektem i `active`, aby se obnovená scéna nezapsala do jiného vzhledu. Přepnutí samo není neuložená změna ani krok Zpět (výjimka: scéna, která neodpovídá žádnému vzhledu, se dá vrátit).

Klávesy čte `looks_ui::look_keys` z `ButtonInput<KeyCode>` (`Digit1`–`Digit9`), tedy podle fyzické polohy, a řadí stejnou akci jako tlačítko: `Action::RecallPreset`, se Shiftem `Action::RecallLook`.

## Historie, objekty a pohledy

**Zpět/Znovu (`Session`).** Historie jsou celé kopie `Project` (nejvýše 200). `commit_history()` zapíše krok, jen když se projekt od posledního kroku změnil; editor ho volá po každém snímku, kdy uživatel nedrží myš ani klávesu a nepíše (`ui::record_history`). Po kroku zpět se z výběru vyřadí neexistující objekty. Živý stav (`live`, fáze) a stav editoru se nevracejí.

**Tvary.** `Shape::Cube` a `Shape::Sphere`. Každý tvar má jeden sdílený mesh s lokální pozicí v UV kanálech, takže shader funguje stejně. Výběr kliknutím počítá `camera::ray_object` (kvádr nebo elipsoid). `SceneObject` si pamatuje i tvar, protože stejné ID může po smazání patřit jinému tvaru.

**Pohledy.** `Editor::view` určuje jedinou scénu ve středu okna (pracovní, projekce, Monster). Obě kamery kreslí do svých textur stále, přepíná se jen zobrazení.

## Materiály a efekt

**Data (`core`).** `Material` = ID, název, efekt (`stripes`), mapování, dvě sRGB barvy a mapa výchozích hodnot parametrů. Objekt má volitelné `material` a mapu `face_materials`; `Object::face_material` dává přednost přepsání stěny. Efekt popisuje své živé parametry tabulkou `ParamDef` (klíč, popisek, jednotka, rozsah, výchozí hodnota) a Monster mód i editor materiálu se z ní skládají. Další efekt tak může vystavit jiné posuvníky.

**Živý stav (`Session`).** `live` jsou dočasné hodnoty, `param()` vrací živou nebo uloženou. `phases` drží pro každý materiál polohu efektu v periodách. `tick_effects(dt)` ji každý snímek **přičítá** (`fáze = fáze + rychlost · dt mod 1`), proto změna rychlosti nezpůsobí skok. Nezávisí na animačním čase.

**GPU (`editor`).** Každá kostka má vlastní asset `ExtendedMaterial<StandardMaterial, StripesExtension>` s uniformem pro šest stěn (barvy, hustota, šířka, fáze, mapování). Bevy 0.20 napojuje vlastní shadery na svou PBR pipeline přes **WESL** (WGSL s `import`), proto je soubor `stripes.wesl`; je zabalený v binárce (`embedded_asset!`).

Mesh kostky nese v UV kanálech lokální pozici vrcholu. Shader z ní:

- určí stěnu podle převládající osy (zkosená hrana se rozdělí napůl mezi sousední stěny, takže na ní nezůstane bílý šev),
- v režimu *Na objektu* počítá pole z lokální pozice (před měřítkem), v režimu *Přes sestavu* ze světové pozice,
- pole je `dot(pozice, směr) · hustota − fáze`, směr `(1, 0.8, −1)` normalizovaný; hrany pruhu vyhlazuje podle `fwidth`.

Stěna bez efektu se vykreslí jako v M1 (bílá, osvětlená). Stěna s efektem vrací přímo lineární barvu; bez tónového mapování tak v obraze vyjde přesně zvolená sRGB barva. Obě kamery vidí tytéž entity a tentýž uniform, tedy stejný okamžik efektu.

Změna zdrojového kódu shaderu vyžaduje nové sestavení.

**Přiřazení.** `Session::set_surface_material` a `set_selection_face` nastaví materiál celého povrchu, resp. jedné stěny, všem označeným objektům (koule stěny ignoruje). Nové materiály berou barvu z `material::PALETTE`, aby se hned lišily. `ParamDef::step` určuje krok šipek, takže ho další efekt dostane s definicí parametrů.

## Skupiny a společná úprava

Skupina (`Group`) je jen pojmenovaný seznam ID objektů; nemá vlastní transformaci ani entitu. Společná úprava (`Session::set_group_delta`) si při prvním pohybu zapamatuje výchozí hodnoty označených objektů a každou další hodnotu počítá z nich (`GroupDelta::apply`: posun a rotace se přičtou, měřítko se vynásobí `1 + procenta/100`). Výsledek se zapisuje běžnou cestou `set_values`, tedy do základu, nebo do rozpracovaných póz. Zapamatovaný stav platí, jen dokud sedí výběr, režim, čas a hodnoty objektů.

## Transformace

- Souřadnice: pravotočivé, **+X doprava, +Y nahoru, +Z k divákovi**; jednotka metr.
- Kostka má hranu 1 m a počátek ve středu.
- Rotace se ukládá jako Eulerovy úhly ve stupních `[x, y, z]`. Matice/kvaternion = `Ry · Rx · Rz` (glam `EulerRot::YXZ`). Stejná konvence platí pro kostky i projektor.

Skládání základu `B` a relativní animační pózy `A` (`Pose::compose`):

```
pozice   = B.pozice + A.pozice          (posun v osách scény)
rotace   = B.rotace * A.rotace          (animace v lokálních osách kostky)
měřítko  = B.měřítko ⊙ A.měřítko        (po složkách)
```

Pro vykreslení se z výsledku složí standardní `translace · rotace · měřítko`, kolem středu kostky. Zkosení nevzniká.

## Animace a čas

- Klíč = čas + celá relativní transformace. Klíče jsou v objektu seřazené, časy zaokrouhlené na 1 ms; dva časy ve stejné milisekundě jsou tentýž klíč.
- Mezi klíči: posun a měřítko lineárně, rotace **slerp kvaternionů po kratší cestě**. Easing zatím není.
- Důsledek reprezentace: rozdíl dvou sousedních klíčů o 360° není otáčka. Celou otáčku je potřeba rozdělit do kroků menších než 180°. Při rozdílu přesně 180° není směr určen.
- Mimo rozsah klíčů se drží krajní póza; bez klíčů je póza neutrální.
- Čas posouvá `Session::tick(dt)` voláný systémem `actions::playback`. Ve smyčce `čas = (čas + dt) mod délka`, jinak se zastaví na konci.
- Úprava pózy v režimu Animace (`Session::set_values`) klíč nevytváří; uloží se do `Session::drafts` (ID objektu → relativní póza). Draft platí pro libovolný čas, dokud ho nespotřebuje `insert_key` nebo ho uživatel nezahodí; při přehrávání se nezobrazuje. Neukládá se. Rozdíl menší než 0,0006 se za úpravu nepovažuje.
- `Session::move_selection_keys` přesouvá klíče na jiný čas a odmítne přepsat existující.

Zobrazená póza (`displayed_pose`):

| Stav | Co se zobrazí |
|---|---|
| Rozmístění | základ |
| Animace, náhled vypnutý | základ |
| Animace, náhled zapnutý | základ ∘ interpolace v čase |

## Kamery a vykreslování náhledu

Scéna existuje jen jednou. Dívají se na ni dvě 3D kamery a každá kreslí do vlastní textury, kterou egui zobrazí v panelu:

| Kamera | Render vrstvy | Cíl | Pozadí |
|---|---|---|---|
| pracovní | 0 + 1 | textura o velikosti panelu | tmavě modrošedé |
| projektor | jen 0 | textura v rozlišení projektu (1280×720) | černé (= projektor nesvítí) |
| UI | žádná | okno | – |

Vrstva 0 jsou kostky a světla, vrstva 1 pomůcky editoru (gizmos: mřížka, obrys výběru, hrany kostek s efektem, jehlan projektoru). Pomůcky se tak do projekčního výstupu nemohou dostat. Panel projektoru zachovává poměr stran doplněním okrajů.

Osvětlení je pouze pro čitelnost náhledu (několik směrových světel a ambient, bez tónového mapování, bez stínů). Kostky mají mírně zkosené hrany, aby byly vidět spáry mezi dotýkajícími se bílými tělesy. Zkosení je jen vizuální; výběr počítá s přesným kvádrem.

Ruční řízení projektoru (`camera::fly`, `camera::look`) mění přímo `project.projector`; stav „jsem v kameře“ je jen v `Editor` a neukládá se.

## Pořadí zpracování

1. `Update`: požadavek na zavření → fronta akcí (`actions::run`, hlavní vlákno kvůli nativním dialogům) → přehrávání.
2. `EguiPrimaryContextPass`: UI upraví hodnoty a zařadí akce. Panely se zpracovávají tak, aby se rozepsané pole potvrdilo dřív, než se změní výběr nebo čas.
3. `PostUpdate`: synchronizace entit a kamer, pomůcky.

## Kam se připojí další etapy

- **Další efekty a vstupy shaderu:** vestavěný efekt je varianta `Effect` s tabulkou parametrů a větev v `stripes.wesl`; textury nebo zvuk pro vlastní shadery znamenají rozšířit obal v `core::shader` a uniform v `custom.rs`.
- **Vstupní akce a gamepad (M5):** `actions::Action` je seznam pojmenovaných akcí a `Editor::queue` jejich vstup; tlačítka i klávesy ho už používají. Gamepad bude jen další zdroj. Spojité živé parametry se mění přes `Session::set_live`; gamepad je může volat stejně jako posuvníky.
- **Výstup na druhý displej (M4):** projektorová kamera už kreslí do samostatné textury v daném rozlišení; přibude okno, které ji zobrazí na celou plochu.
