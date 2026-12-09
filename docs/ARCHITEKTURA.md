# Architektura (M1)

## Dvě vrstvy

```
crates/core   (glam, serde)          crates/editor   (Bevy, bevy_egui, rfd)
  project.rs  data + validace + I/O    main.rs      sestavení aplikace
  timeline.rs klíče a interpolace      actions.rs   pojmenované akce, dialogy, přehrávání
  session.rs  stav editace             scene.rs     entity, kamery, světla, pomůcky
  math.rs     transformace             ui.rs        panely egui
  camera.rs   orbit, projektor, paprsek
```

`core` nezná Bevy ani GPU, takže jeho chování lze testovat bez okna.

## Zdroj pravdy

Jediný zdroj pravdy je `tms_core::Session`:

- `session.project: Project` – všechno, co se ukládá, včetně skupin.
- Stav editoru, který se **neukládá**: výběr (seznam ID), rozpracovaná skupinová úprava, režim, náhled zap/vyp, aktuální čas, přehrávání, cesta k souboru.

Pracovní kamera (`Orbit`) a stavová zpráva jsou v editorovém resource `Editor`.

Entity Bevy jsou jen **obraz** těchto dat. Systém `scene::sync_objects` každý snímek vytvoří/zruší entity podle `project.objects` a nastaví jim `Transform` z `Session::displayed_pose`. Z entit se nikdy nic nečte zpět. Vazbou je komponenta `SceneObject(String)` se stabilním ID z projektu; `Entity` ID enginu se nikam neukládá. Výběr kliknutím se počítá z dat (paprsek × orientovaný kvádr v `camera.rs`), ne z entit.

Neuložené změny se poznají porovnáním `project` s kopií z posledního uložení/otevření, takže vrácení hodnoty zpět příznak zase zruší.

## Skupiny a společná úprava

Skupina (`Group`) je jen pojmenovaný seznam ID objektů; nemá vlastní transformaci ani entitu. Společná úprava (`Session::set_group_delta`) si při prvním pohybu zapamatuje výchozí hodnoty označených objektů a každou další hodnotu počítá z nich (`GroupDelta::apply`: posun a rotace se přičtou, měřítko se vynásobí `1 + procenta/100`). Výsledek se zapisuje běžnou cestou `set_values`, tedy do základu, nebo do klíčů. Zapamatovaný stav platí, jen dokud sedí výběr, režim, čas a hodnoty objektů.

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
- Úprava pózy v režimu Animace (`Session::set_values`) rovnou zapíše klíč v aktuálním čase. První klíč objektu mimo čas 0 doplní neutrální klíč v 0 s. Rozdíl menší než 0,0006 se za úpravu nepovažuje, protože číselné pole po opuštění vrací zaokrouhlenou zobrazenou hodnotu.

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

Vrstva 0 jsou kostky a světla, vrstva 1 pomůcky editoru (gizmos: mřížka, obrys výběru, jehlan projektoru). Pomůcky se tak do projekčního výstupu nemohou dostat. Panel projektoru zachovává poměr stran doplněním okrajů.

Osvětlení je pouze pro čitelnost náhledu (několik směrových světel a ambient, bez tónového mapování, bez stínů). Kostky mají mírně zkosené hrany, aby byly vidět spáry mezi dotýkajícími se bílými tělesy. Zkosení je jen vizuální; výběr počítá s přesným kvádrem.

Ruční řízení projektoru (`camera::fly`, `camera::look`) mění přímo `project.projector`; stav „jsem v kameře“ je jen v `Editor` a neukládá se.

## Pořadí zpracování

1. `Update`: požadavek na zavření → fronta akcí (`actions::run`, hlavní vlákno kvůli nativním dialogům) → přehrávání.
2. `EguiPrimaryContextPass`: UI upraví hodnoty a zařadí akce. Panely se zpracovávají tak, aby se rozepsané pole potvrdilo dřív, než se změní výběr nebo čas.
3. `PostUpdate`: synchronizace entit a kamer, pomůcky.

## Kam se připojí další etapy

- **Materiály a shadery (M2/M3):** nové uložitelné kolekce v `Project` (materiály, přiřazení podle ID objektu), zvýšení verze formátu s migrací z verze 1. V `scene.rs` dnes všechny kostky sdílejí jeden `StandardMaterial` v `CubeAssets`; tam se bude vybírat materiál podle dat objektu. Společné mapování přes sestavu potřebuje v shaderu pozici ve světových souřadnicích, lokální mapování v souřadnicích objektu.
- **Vstupní akce a gamepad (M5):** `actions::Action` je seznam pojmenovaných akcí a `Editor::queue` jejich vstup; tlačítka i klávesy ho už používají. Gamepad bude jen další zdroj. Spojité parametry (živé ovládání) zatím žádnou akci nemají.
- **Výstup na druhý displej (M4):** projektorová kamera už kreslí do samostatné textury v daném rozlišení; přibude okno, které ji zobrazí na celou plochu.
