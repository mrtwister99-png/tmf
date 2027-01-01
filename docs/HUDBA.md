# Hudba

Program umí poslouchat, co hraje, a výsledek podat shaderům. Vzor pak
pulzuje na kick, dýchá v rytmu beatu a barví se podle pásem. Nic se
nenahrává a nikam se neposílá: zvuk se jen průběžně měří.

## Odkud brát zvuk

Panel **Hudba** je vpravo ve fázi 1 (Scéna a animace), nad Shaderdexem.
Vstup se vybírá v nabídce:

| Vstup | Kdy |
| --- | --- |
| **Vypnuto** | Shadery dostanou samé nuly, vzory stojí. |
| **Zvuk z počítače** | Doma nejlepší: chytí přehrávač, DJ software i prohlížeč (Windows tomu říká loopback). |
| **Vstup zvukovky** | Na párty nejlepší: z mixáku do linkového vstupu. Poslouchá přesně to, co hraje, bez hluku sálu. |
| **Demo (falešný beat)** | Na ladění shaderů bez hudby; tempo se nastaví posuvníkem. |

Tlačítko **↻** znovu projde zvukovky, když se některá připojí až za běhu.
Zařízení, které zmizí, poslech sám vypne a napíše proč.

**Zesílení** přitáhne tichý vstup. Měřáky mají při hudbě kmitat zhruba do
tří čtvrtin; když jsou pořád nahoře, ubrat, když se sotva hnou, přidat.

Pod nastavením je hlasitost samotného vstupu v decibelech, ještě před
rozborem. Je na ní vidět rozdíl mezi „nic nepřichází“ a „přichází to
potichu“: pod −45 dB panel rovnou napíše, že skoro nic nejde. U zvuku
z počítače se měří to, co jde do reproduktorů, takže při ztlumeném systému
slyší program taky potichu.

## Žánr

Žánr nastaví rozsah tempa a rychlost doběhů. Bez rozsahu by odhad u rychlé
hudby rád spadl na poloviční tempo a u pomalé na dvojnásobné.

| Žánr | Tempo |
| --- | --- |
| Minimal | 120–140 |
| Tekno / acid | 145–175 |
| Hardtek | 170–205 |
| Frenchcore | 195–230 |

## Měřáky

Pod nastavením jsou sloupce **bass**, **mid**, **treb**, **level** a
**flux**, tečka, která blikne na každý kick, a odhadnuté tempo. V Monster
módu je zkrácená podoba (tři pásma, tečka, tempo) nad materiálem, aby bylo
při hraní vidět, že se beat chytá správně.

## Co vidí shader

Ve struktuře `Surface` přibyla hudba. Všechno je 0 až 1 (kromě `bpm`)
a při vypnutém vstupu nula, takže shader bez hudby vypadá jako dřív.

| Pole | Co to je |
| --- | --- |
| `s.level` | celková hlasitost |
| `s.bass` | 35 až 160 Hz: kick a sub |
| `s.mid` | 160 Hz až 2,5 kHz: linka, perkuse, zkreslený kick |
| `s.treb` | 2,5 až 12 kHz: hihaty a šum |
| `s.kick` | náraz: skočí na 1 a rychle spadne |
| `s.beat` | fáze beatu 0 až 1, běží plynule i mezi kicky |
| `s.takt` | fáze taktu (čtyři beaty) 0 až 1 |
| `s.flux` | jak moc se zvuk právě mění – chytá projíždějící filtr |
| `s.energie` | pomalý průměr hlasitosti: pozná breakdown od dropu |
| `s.bpm` | odhadnuté tempo (jediné, co není 0 až 1) |

Pár řádků, které stačí:

```wgsl
let meritko = p.velikost * (1.0 + s.kick * 0.3);
let pulz = exp(-s.beat * 4.0);
barva += p.vzor * s.bass * 0.6;
bod.x += sin(bod.y * 6.0 + s.phase) * s.flux * 0.15;
```

Hotová ukázka je šablona **Zvuk** v Shaderové dílně: ekvalizér se třemi
pásmy pod sebou a zábleskem na kick.

## Jak to uvnitř funguje

```text
zvukovka → obsluha jen sloučí kanály a odloží vzorky
         → jednou za snímek: Hannovo okno, FFT 2048 vzorků
         → pásma, obálky, normalizace podle klouzavého maxima
         → detekce kicku, odhad tempa, fáze beatu
         → uniform shaderu spolu s časem a fází
```

Normalizace je důležitější než samotné FFT: každé pásmo se dělí svým
klouzavým maximem, takže hodnoty jedou zhruba 0 až 1 bez ohledu na to, jak
nahlas se hraje. Pod −48 dB se pásmo bere jako ticho, aby normalizace
nevytáhla na maximum šum.

Kick se nepozná jen z basů – u tvrdé hudby leze zkreslení do středů –, ale
jako nástup energie v pásmu 40 až 180 Hz nad pomalým průměrem, s ochrannou
dobou 0,17 s proti dvojímu spuštění na jednom úderu. Z rozestupů kicků se
počítá tempo (prostřední hodnota z posledních dvanácti, složená půlením
nebo zdvojením do rozsahu žánru) a fáze beatu se k úderům dorovnává
plynule, ne skokem – kdyby skákala, vizuál by při každém kicku cukl.
V breakdownu, kde kick zmizí, běží fáze dál na posledním tempu.

Zpoždění je zhruba 30 až 60 ms. Při 190 BPM trvá beat 316 ms, takže to
oko nepozná.

Rozbor je v `crates/core/src/audio.rs` a jde zkoušet testy bez zvukovky
(`crates/core/tests/audio.rs`); zachycení zvuku přes `cpal` je
v `crates/editor/src/audio.rs`.
