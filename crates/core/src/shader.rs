//! Vlastní shadery: deklarace parametrů v komentářích, sestavení celého WGSL
//! modulu a jeho kontrola stejným překladačem (`naga`), jaký používá renderer.
//!
//! Autor píše jen funkci `shade`; vstupy, uniformy a vstupní bod fragment
//! shaderu doplní [`compile`]. Modul je čisté WGSL bez importů, takže to, co
//! projde kontrolou zde, je doslova to, co dostane grafická karta.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// Číslo bind group materiálu v rendereru (hlídá ho editor při překladu).
pub const BIND_GROUP: usize = 3;
pub const MAX_NUMBERS: usize = 8;
pub const MAX_COLORS: usize = 4;
pub const MAX_SOURCE_BYTES: usize = 32 * 1024;

/// Shader uložený v projektu. Drží vždy jen ověřený zdrojový kód.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaderAsset {
    pub id: String,
    pub name: String,
    pub source: String,
}

/// Číselný parametr, vestavěný i vlastní.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamSpec {
    pub key: String,
    pub label: String,
    pub unit: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub step: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorSpec {
    pub key: String,
    pub label: String,
    pub default: [u8; 3],
}

/// Ověřený shader připravený pro grafickou kartu.
#[derive(Clone, Debug, PartialEq)]
pub struct Compiled {
    pub source: String,
    /// Celý WGSL modul s obalem.
    pub module: String,
    pub numbers: Vec<ParamSpec>,
    pub colors: Vec<ColorSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderError {
    /// Řádek v autorově kódu (od 1), pokud ho lze určit.
    pub line: Option<usize>,
    pub message: String,
}

impl std::fmt::Display for ShaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "řádek {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

fn error(line: impl Into<Option<usize>>, message: impl Into<String>) -> ShaderError {
    ShaderError {
        line: line.into(),
        message: message.into(),
    }
}

/// Šablony pro „Nový ze šablony“: (název, zdroj).
pub const TEMPLATES: [(&str, &str); 16] = [
    ("Pásy", include_str!("templates/pasy.wgsl")),
    ("Pruhy", include_str!("templates/pruhy.wgsl")),
    ("Bubliny", include_str!("templates/bubliny.wgsl")),
    ("Kolečka", include_str!("templates/kolecka.wgsl")),
    ("Voda", include_str!("templates/voda.wgsl")),
    ("Mráz", include_str!("templates/mraz.wgsl")),
    ("Sníh", include_str!("templates/snih.wgsl")),
    ("Láva", include_str!("templates/lava.wgsl")),
    ("Oheň", include_str!("templates/ohen.wgsl")),
    ("Pixely", include_str!("templates/pixely.wgsl")),
    ("Neon hrany", include_str!("templates/neon.wgsl")),
    ("Ocel", include_str!("templates/ocel.wgsl")),
    ("Matný", include_str!("templates/matny.wgsl")),
    ("Beton", include_str!("templates/beton.wgsl")),
    ("Kaleidoskop", include_str!("templates/kaleidoskop.wgsl")),
    ("Zvuk", include_str!("templates/zvuk.wgsl")),
];

/// Krok šipky: zhruba čtyřicetina rozsahu zaokrouhlená na 1, 2 nebo 5.
fn arrow_step(range: f32) -> f32 {
    let raw = range / 40.0;
    let scale = 10_f32.powf(raw.log10().floor());
    let unit = match raw / scale {
        m if m < 1.5 => 1.0,
        m if m < 3.5 => 2.0,
        m if m < 7.5 => 5.0,
        _ => 10.0,
    };
    ((unit * scale) * 1000.0).round().max(1.0) / 1000.0
}

/// Rozdělí `jméno "Popisek" zbytek`.
fn split_declaration(rest: &str) -> Option<(&str, &str, Vec<&str>)> {
    let (key, rest) = rest.trim().split_once(char::is_whitespace)?;
    let rest = rest.trim_start().strip_prefix('"')?;
    let (label, rest) = rest.split_once('"')?;
    Some((key, label, rest.split_whitespace().collect()))
}

fn valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !key.starts_with("tms_")
}

fn parse_color(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// Jen deklarace parametrů, bez překladu (levné, volá se i každý snímek).
pub fn declarations(source: &str) -> Result<(Vec<ParamSpec>, Vec<ColorSpec>), ShaderError> {
    let mut numbers: Vec<ParamSpec> = Vec::new();
    let mut colors: Vec<ColorSpec> = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let line_no = index + 1;
        let Some(rest) = line.trim().strip_prefix("//!") else {
            continue;
        };
        let rest = rest.trim();
        let (kind, rest) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        if kind != "param" && kind != "color" {
            return Err(error(line_no, "po //! čekám „param“ nebo „color“."));
        }
        let Some((key, label, values)) = split_declaration(rest) else {
            return Err(error(
                line_no,
                "tvar je: //! param jméno \"Popisek\" min max výchozí",
            ));
        };
        if !valid_key(key) {
            return Err(error(
                line_no,
                format!("jméno „{key}“: jen malá písmena bez háčků, číslice a _."),
            ));
        }
        if label.trim().is_empty() {
            return Err(error(line_no, "popisek nesmí být prázdný."));
        }
        if numbers.iter().any(|p| p.key == key) || colors.iter().any(|c| c.key == key) {
            return Err(error(line_no, format!("jméno „{key}“ je použité dvakrát.")));
        }
        if kind == "color" {
            let default = match values.as_slice() {
                [text] => parse_color(text),
                _ => None,
            };
            let Some(default) = default else {
                return Err(error(line_no, "barva se píše jako #rrggbb."));
            };
            colors.push(ColorSpec {
                key: key.into(),
                label: label.into(),
                default,
            });
            continue;
        }
        let parsed: Vec<f32> = values
            .iter()
            .filter_map(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite() && v.abs() <= 1000.0)
            .collect();
        let [min, max, default] = parsed[..] else {
            return Err(error(
                line_no,
                "čekám tři čísla: minimum maximum výchozí (s tečkou).",
            ));
        };
        if values.len() != 3 || min >= max || !(min..=max).contains(&default) {
            return Err(error(
                line_no,
                "musí platit minimum ≤ výchozí ≤ maximum a minimum < maximum.",
            ));
        }
        let step = arrow_step(max - min);
        numbers.push(ParamSpec {
            key: key.into(),
            label: label.into(),
            unit: String::new(),
            min,
            max,
            default,
            step,
        });
    }
    if numbers.len() > MAX_NUMBERS {
        return Err(error(
            None,
            format!("nejvýše {MAX_NUMBERS} číselných parametrů."),
        ));
    }
    if colors.len() > MAX_COLORS {
        return Err(error(None, format!("nejvýše {MAX_COLORS} barvy.")));
    }
    Ok((numbers, colors))
}

/// Zakázané konstrukce. Cyklus bez konce by zastavil grafickou kartu a s ní
/// celou aplikaci; vazby a vstupní body patří obalu.
fn forbidden(source: &str) -> Result<(), ShaderError> {
    let mut in_block = 0_u32;
    for (index, line) in source.lines().enumerate() {
        let mut code = String::new();
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match (c, chars.peek()) {
                ('/', Some('*')) => {
                    chars.next();
                    in_block += 1;
                    code.push(' ');
                }
                ('*', Some('/')) if in_block > 0 => {
                    chars.next();
                    in_block -= 1;
                }
                ('/', Some('/')) if in_block == 0 => break,
                _ if in_block == 0 => code.push(c),
                _ => {}
            }
        }
        for word in code.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '@')) {
            let message = match word {
                "loop" | "for" | "while" => {
                    "cykly dílna nepovoluje: cyklus bez konce by shodil grafickou kartu."
                }
                "@group" | "@binding" => "vlastní vazby (@group, @binding) nejsou povolené.",
                "@fragment" | "@vertex" | "@compute" => {
                    "vstupní bod doplní dílna; pište jen funkci shade."
                }
                _ => continue,
            };
            return Err(error(index + 1, message));
        }
    }
    Ok(())
}

const PRELUDE: &str = "\
struct TmsFace {
    // x: čas, y: fáze, z: mapování (1 objekt, 2 sestava), w: 1 = stěna patří téhle vrstvě.
    settings: vec4<f32>,
    numbers: array<vec4<f32>, 2>,
    colors: array<vec4<f32>, 4>,
}
struct TmsData {
    faces: array<TmsFace, 6>,
    // Poloha objektu v základním rozložení.
    rest: mat4x4<f32>,
    // Směr vzhůru v osách objektu.
    up: vec4<f32>,
    // Hudba; rozbalená ve `Surface`, pro všechny stěny stejná.
    audio: array<vec4<f32>, 3>,
}
@group(GROUP) @binding(0) var<uniform> tms_data: TmsData;

struct TmsVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
}

struct Surface {
    pos: vec3<f32>,
    uv: vec2<f32>,
    face: i32,
    radius: f32,
    time: f32,
    phase: f32,
    // Poloha na objektu (−0.5 až 0.5), nezávisle na mapování.
    local: vec3<f32>,
    // Skutečná poloha v prostoru a směr vzhůru v osách objektu – pro vzory,
    // které se řídí tíhou (sníh, oheň).
    world: vec3<f32>,
    up: vec3<f32>,
    // Hudba: všechno 0 až 1 a nula, když nic nehraje. Podrobně v HUDBA.md.
    // Celková hlasitost.
    level: f32,
    // Pásma: kick a sub, linka a perkuse, hihaty.
    bass: f32,
    mid: f32,
    treb: f32,
    // Náraz při kicku: skočí na 1 a rychle spadne.
    kick: f32,
    // Fáze beatu a celého taktu (čtyři beaty); běží plynule i mezi kicky.
    beat: f32,
    takt: f32,
    // Jak moc se zvuk právě mění – na projíždějící filtr.
    flux: f32,
    // Pomalý průměr hlasitosti: pozná breakdown od dropu.
    energie: f32,
    // Odhadnuté tempo (není 0 až 1).
    bpm: f32,
}

fn band(field: f32, width: f32) -> f32 {
    let footprint = max(fwidth(field), 0.00001);
    let center = width * 0.5;
    let distance = abs(fract(field - center + 0.5) - 0.5);
    return clamp((center - distance) / footprint + 0.5, 0.0, 1.0);
}

fn hash(cell: vec3<f32>) -> vec3<f32> {
    var p = fract(cell * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}

// Pořadí stěn: +X, −X, +Y, −Y, +Z, −Z.
fn tms_face_index(p: vec3<f32>) -> i32 {
    let a = abs(p);
    if a.x >= a.y && a.x >= a.z {
        return select(1, 0, p.x >= 0.0);
    }
    if a.y >= a.z {
        return select(3, 2, p.y >= 0.0);
    }
    return select(5, 4, p.z >= 0.0);
}

// Tvary s vlastními stěnami nesou číslo stěny v uv_b.y, jinak 0.
fn tms_face_of(p: vec3<f32>, tag: f32) -> i32 {
    if tag > 0.5 {
        return i32(tag + 0.5) - 1;
    }
    return tms_face_index(p);
}

fn tms_on_face(p: vec3<f32>, face: i32) -> vec2<f32> {
    if face == 0 {
        return vec2<f32>(-p.z, p.y);
    }
    if face == 1 {
        return p.zy;
    }
    if face == 2 {
        return vec2<f32>(p.x, -p.z);
    }
    if face == 3 {
        return p.xz;
    }
    if face == 4 {
        return p.xy;
    }
    return vec2<f32>(-p.x, p.y);
}
";

fn wrap(source: &str, numbers: &[ParamSpec], colors: &[ColorSpec]) -> (String, usize) {
    let mut module = PRELUDE.replace("GROUP", &BIND_GROUP.to_string());
    module.push_str("\nstruct Params {\n");
    for p in numbers {
        let _ = writeln!(module, "    {}: f32,", p.key);
    }
    for c in colors {
        let _ = writeln!(module, "    {}: vec3<f32>,", c.key);
    }
    if numbers.is_empty() && colors.is_empty() {
        module.push_str("    tms_none: f32,\n");
    }
    module.push_str("}\n\n");
    let before = module.lines().count();
    module.push_str(source);

    let mut args: Vec<String> = (0..numbers.len())
        .map(|i| format!("face.numbers[{}][{}]", i / 4, i % 4))
        .collect();
    args.extend((0..colors.len()).map(|i| format!("face.colors[{i}].rgb")));
    if args.is_empty() {
        args.push("0.0".into());
    }
    let _ = write!(
        module,
        "
@fragment
fn fragment(in: TmsVertex) -> @location(0) vec4<f32> {{
    let local = vec3<f32>(in.uv, in.uv_b.x);
    let index = tms_face_of(local, in.uv_b.y);
    let face = tms_data.faces[index];
    if face.settings.w < 0.5 {{
        discard;
    }}
    let on_object = face.settings.z < 1.5;
    let flat_pos = tms_on_face(local, index);
    // Přes sestavu se vzor rozkládá podle základního rozložení a s objektem se
    // pak hýbe; kdyby stál v prostoru, po otočení by se rozpadl.
    let rest = (tms_data.rest * vec4<f32>(local, 1.0)).xyz;
    var normals = array<vec3<f32>, 6>(
        vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0),
        vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, -1.0, 0.0),
        vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 0.0, -1.0),
    );
    let rest_face = tms_face_index((tms_data.rest * vec4<f32>(normals[index], 0.0)).xyz);
    let surface = Surface(
        select(rest, local, on_object),
        flat_pos + vec2<f32>(0.5, 0.5),
        select(rest_face, index, on_object),
        select(length(rest - vec3<f32>(0.0, 1.0, 0.0)), length(flat_pos), on_object),
        face.settings.x,
        face.settings.y,
        local,
        in.world_position.xyz,
        tms_data.up.xyz,
        tms_data.audio[0].x,
        tms_data.audio[0].y,
        tms_data.audio[0].z,
        tms_data.audio[0].w,
        tms_data.audio[1].x,
        tms_data.audio[1].y,
        tms_data.audio[1].z,
        tms_data.audio[1].w,
        tms_data.audio[2].x,
        tms_data.audio[2].y,
    );
    let color = shade(surface, Params({}));
    return vec4<f32>(color, 1.0);
}}
",
        args.join(", ")
    );
    (module, before)
}

const CONTROLS: &str = include_str!("templates/ovladani.wgsl");
const SPEED_LINE: &str = "//! param speed \"Rychlost\" 0 3 1\n";

/// Shader, který kromě rychlosti nic nenastavuje (typicky převzatý odjinud),
/// dostane obecné posuvníky: velikost, otočení, posun, odstín, sytost a jas.
/// Ve výchozí poloze vypadá stejně jako předtím. `None` = shader má vlastní
/// ovládání, nebo ho takhle doplnit nejde.
pub fn with_controls(source: &str) -> Option<String> {
    let (numbers, colors) = declarations(source).ok()?;
    if !colors.is_empty() || numbers.iter().any(|p| p.key != "speed") {
        return None;
    }
    if !source.contains("fn shade(") || source.contains("shade_base") {
        return None;
    }
    let mut out = source.replacen("fn shade(", "fn shade_base(", 1);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(CONTROLS);
    if numbers.is_empty() {
        out.push_str(SPEED_LINE);
    }
    compile(&out).ok()?;
    Some(out)
}

/// Zkontroluje autorův kód a vrátí modul pro grafickou kartu.
pub fn compile(source: &str) -> Result<Compiled, ShaderError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(error(None, "kód je delší než 32 kB."));
    }
    let (numbers, colors) = declarations(source)?;
    forbidden(source)?;
    let (module, before) = wrap(source, &numbers, &colors);
    let user_lines = source.lines().count();
    // Řádek v modulu → řádek v autorově kódu.
    let user_line = |line: u32| {
        (line as usize)
            .checked_sub(before)
            .filter(|l| (1..=user_lines).contains(l))
    };
    let outside = |message: String| {
        if source.contains("fn shade") {
            format!(
                "kód neodpovídá tvaru fn shade(s: Surface, p: Params) -> vec3<f32>. ({message})"
            )
        } else {
            "chybí funkce fn shade(s: Surface, p: Params) -> vec3<f32>.".to_owned()
        }
    };
    let report = |line: Option<u32>, message: String| match line.and_then(user_line) {
        Some(line) => error(line, message),
        None => error(None, outside(message)),
    };

    let parsed = naga::front::wgsl::parse_str(&module).map_err(|e| {
        let line = e.location(&module).map(|l| l.line_number);
        report(line, e.message().to_owned())
    })?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&parsed)
    .map_err(|e| {
        let line = e.location(&module).map(|l| l.line_number);
        let mut message = e.as_inner().to_string();
        let mut cause = std::error::Error::source(e.as_inner());
        while let Some(inner) = cause {
            let _ = write!(message, ": {inner}");
            cause = inner.source();
        }
        report(line, message)
    })?;

    Ok(Compiled {
        source: source.to_owned(),
        module,
        numbers,
        colors,
    })
}
