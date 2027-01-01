# Shaderová dílna

Dílna slouží k psaní vlastního shaderu pro jeden materiál: zdrojový kód, náhled na kostce a ovládání parametrů vedle sebe. Náhled kreslí tentýž renderer, materiál a mesh jako scéna.

## První pokus

```powershell
cargo run -- examples/shaderova-dilna.tms.json
```

1. Nahoře **2 · Projektor** (pravý bok je vidět odtud; výchozí pracovní kamera na něj nevidí).
2. Zpět na **1 · Scéna a animace**, vpravo **Materiály a stěny** → **Červený bok** → **Otevřít v Shaderové dílně**.
3. **Duplikovat**.
4. Na řádku 16 změňte `let pole = s.pos.y;` na `let pole = s.pos.y + s.pos.x - s.pos.z;`
5. **▶ Vyzkoušet** (`Ctrl+Enter`) – v náhledu jsou šikmé pásy, scéna zatím beze změny.
6. **✔ Použít na materiál**, pak **Zpět do editoru**.

## Tři verze kódu

| Verze | Co to je | Jak se změní |
|---|---|---|
| text v editoru | rozpracovaný návrh | psaním |
| náhled | poslední kód, který prošel překladem | **Vyzkoušet** |
| scéna | shader uložený na materiálu | **Použít na materiál** |

Když se text od náhledu liší, píše to náhled oranžově a **Použít na materiál** je zakázané. Při chybě zůstane text i poslední funkční náhled; dole je hláška překladače (anglicky) a u čísla řádku značka `▶`. Řádek je místo, kde si překladač chyby všiml, což může být o kousek dál, než kde vznikla (například u chybějícího středníku nebo slova navíc).

**Nový ze šablony** (Pásy, Pruhy, Bubliny, Kolečka, Voda, Mráz, Sníh, Láva, Oheň, Pixely, Neon hrany, Ocel, Matný, Beton, Kaleidoskop, Zvuk) a **Duplikovat** založí nový shader. Otevření materiálu s vestavěným efektem nabídne jeho kopii se stejnými hodnotami; vestavěné efekty se nikdy nemění.

**📂 Otevřít soubor** načte kód ze souboru `.wgsl` nebo `.txt` (UTF-8, do 32 kB) jako nový shader se jménem souboru. Nahradí text v editoru; scéna se změní až po **Použít na materiál**. Soubor musí být napsaný pro dílnu (funkce `shade`, viz níže), cizí shadery (například ze Shadertoy) se musí přepsat. Soubor s chybou se otevře také, chyba je vidět dole.

Jak která položka v efektech vypadá, ukáže **Shaderdex** v pravém panelu fáze 1 (viz [OVLADANI.md](OVLADANI.md)): kreslí vybraný shader naživo na kouli, na krabici a na ploše.

Shader může reagovat na hudbu: `s.bass`, `s.kick`, `s.beat` a další pole struktury `Surface` popisuje [HUDBA.md](HUDBA.md). Šablona **Zvuk** je hotový ekvalizér se zábleskem na kick.

**📂 Přidat soubory do efektů** vezme i víc souborů najednou (v dialogu je označte `Ctrl` nebo `Shift`) a každý přidá do seznamu efektů pod jménem souboru. Kód v editoru, dílna ani scéna se nemění a projdou jen soubory, které se přeloží; u ostatních zpráva říká, co jim je. Soubor se stejným kódem, jaký už v efektech je, se přeskočí, takže jde stejnou složku přidat znovu jen kvůli novým souborům. Celá dávka je jeden krok `Ctrl+Z`. Totéž tlačítko je ve fázi 1 v panelu **Materiály a stěny**, takže dílnu kvůli tomu otevírat nemusíte.

**➕ Přidat efekt** uloží vyzkoušený shader do seznamu efektů (Monster mód i panel materiálu) a scénu nechá být. Vždy vznikne nová položka; se stejným jménem dostane číslo. Do seznamu jde kód, ne polohy posuvníků z dílny: po nasazení platí výchozí hodnoty z řádků `//! param` (nebo hodnoty, které materiál se stejnými jmény už má). Ukládá se s projektem.

Odchod s nepoužitým návrhem se zeptá **Vrátit se do dílny / Zahodit změny**. Nepoužitý návrh se do projektu neukládá.

## Otevření z Monster módu

Dílna si převezme materiál i cíl. Ze skupiny nebo objektu je tlačítko **Použít na „…“**: shader dostane jen cíl (podle potřeby s místní kopií materiálu), stěny s vlastním materiálem zůstanou. Návrat vede zpět do Monsteru se stejným cílem a běžící animací.

## Sdílený materiál a sdílený shader

- Je-li materiál přiřazený na víc místech, **Použít na materiál** se zeptá: **Všude**, nebo **Jen** na jedno místo (vznikne samostatná kopie materiálu).
- Používá-li tentýž shader jiný materiál, jiná pozice nebo neaktivní vzhled, úprava založí nový shader a ostatní zůstanou.
- Dva materiály se stejným shaderem mají vlastní hodnoty parametrů i barev.

## Jak se píše shader

Jazyk je WGSL. Píšete jen funkci, která vrací barvu jednoho bodu (lineární RGB, bez stínování):

```wgsl
//! param rozestup "Rozestup pásů" 0.1 1 0.3
//! color pas "Barva pásu" #ff4628

fn shade(s: Surface, p: Params) -> vec3<f32> {
    return p.pas * band(s.pos.y / p.rozestup - s.phase, 0.5);
}
```

### Parametry

| Řádek | Význam |
|---|---|
| `//! param jméno "Popisek" min max výchozí` | posuvník; v kódu `p.jméno` (`f32`) |
| `//! color jméno "Popisek" #rrggbb` | barva; v kódu `p.jméno` (`vec3<f32>`) |

`jméno` je stálý identifikátor (malá písmena bez háčků, číslice, `_`); podle něj se drží uložené hodnoty, i když popisek nebo rozsah změníte. Nejvýše 8 čísel a 4 barvy. Posuvníky se objeví po **Vyzkoušet** v dílně, po použití i v panelu Materiál a v Monster módu.

Parametr jménem `speed` je zvláštní: nasčítává se do `s.phase`, takže změna rychlosti vzor neposkočí. Bez něj je `s.phase` rovna času.

### Doplněné posuvníky

Shader, který nemá žádný vlastní posuvník kromě rychlosti a žádnou barvu (typicky export odjinud), dostane automaticky **Velikost vzoru, Otočení, Posun do strany, Posun nahoru, Odstín barev, Sytost** a **Jas**. Děje se to při **Otevřít soubor**, **Přidat soubory do efektů**, **Přidat efekt** a při otevření projektu; ve výchozí poloze vypadá efekt stejně. Kód se doplní na konec (původní `shade` se přejmenuje na `shade_base`). Velikost, otočení a posun mění `s.uv`, `s.pos` a `s.local`. Vlastní konstanty uvnitř cizího kódu se za posuvníky nehledají – chcete-li je ovládat, přepište je na `//! param`.

### Vstupy

| | |
|---|---|
| `s.pos` | poloha v metrech: na objektu vůči středu kostky, přes sestavu podle základního rozložení (vzor se pak hýbe s objektem; na koulích vždy na objektu) |
| `s.uv` | poloha na stěně, 0 až 1 |
| `s.face` | 0 +X, 1 −X, 2 +Y, 3 −Y, 4 +Z, 5 −Z |
| `s.radius` | vzdálenost od středu stěny (přes sestavu od středu sestavy) |
| `s.time`, `s.phase` | čas a fáze v sekundách / periodách; opakují se po 1024 |
| `s.local` | poloha na objektu, −0,5 až 0,5, nezávisle na mapování |
| `s.world`, `s.up` | skutečná poloha v prostoru a směr vzhůru v osách objektu (pro sníh, oheň) |
| `s.level`, `s.bass`, `s.mid`, `s.treb` | hudba: hlasitost a tři pásma, 0 až 1 ([HUDBA.md](HUDBA.md)) |
| `s.kick`, `s.beat`, `s.takt` | náraz na kick a fáze beatu a taktu, 0 až 1 |
| `s.flux`, `s.energie`, `s.bpm` | změna spektra, pomalý průměr hlasitosti a odhadnuté tempo |
| `band(poloha, šířka)` | pásy s periodou 1 a vyhlazenou hranou, 0 až 1 |
| `hash(vec3<f32>)` | tři pseudonáhodná čísla 0 až 1 |

### Omezení

- **Cykly (`for`, `while`, `loop`) nejsou povolené.** Cyklus bez konce by zastavil grafickou kartu a s ní celý program.
- Vlastní `@group`, `@binding` a vstupní body nejsou povolené. Textury ani modely shader nedostává. Hudba do něj chodí jen jako pár změřených čísel (`s.bass`, `s.kick`, …), ne jako zvuk.
- Kód do 32 kB. Jména začínající `tms_` patří obalu.
- Kód se kontroluje překladačem `naga` (stejným, jaký používá renderer). Kdyby ovladač grafické karty přesto odmítl program, který kontrolou prošel, aplikace to dnes v dílně neukáže; stěna zůstane prázdná a chyba je jen v konzoli.

## Monster mód a ukládání

Posuvníky v Monster módu mění rovnou hodnoty materiálu, takže se uloží s projektem. Uložené pozice a vzhledy přepíše jen **Aktualizovat**.

Shader se ukládá do projektu i se zdrojovým kódem, soubor nezávisí na žádné cestě na disku. Soubor s kódem, který neprojde překladem, se neotevře.
