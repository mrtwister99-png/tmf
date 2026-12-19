// Efekty „Pruhy“, „Bubliny“ a „Kolečka“. Syntaxe WGSL; `import` je rozšíření WESL, které Bevy 0.20
// vyžaduje pro napojení na svou PBR pipeline.
//
// Kostka bez materiálu (nebo stěna bez efektu) se vykreslí jako dosud, bíle a
// s náhledovým osvětlením. Stěna s efektem svítí přímo zvolenými barvami.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct FaceEffect {
    // Barva vzoru (w = efekt: 0 pruhy, 1 bubliny, 2 kolečka, 3 bubliny na
    // kouli) a pozadí,
    // v lineárním prostoru.
    color: vec4<f32>,
    background: vec4<f32>,
    // x: period na metr, y: šířka / velikost, z: fáze (0..1024),
    // w: mapování – 0 bez efektu, 1 na objektu, 2 přes sestavu.
    settings: vec4<f32>,
}

struct Stripes {
    // Pořadí stěn: +X, −X, +Y, −Y, +Z, −Z.
    faces: array<FaceEffect, 6>,
    // Poloha objektu v základním rozložení.
    rest: mat4x4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> stripes: Stripes;

// Jediný směr šíření v prostoru. Na čele (+Z) i na pravém boku (+X) dává šikmé
// pruhy stejného sklonu, takže přes jejich společnou hranu pokračují rovně.
const DIRECTION: vec3<f32> = vec3<f32>(0.6154575, 0.492366, -0.6154575);

// Stěna podle převládající osy lokální pozice. Zkosená hrana se tak rozdělí
// napůl mezi sousední stěny a nezůstane na ní bílý šev.
fn face_index(p: vec3<f32>) -> i32 {
    let a = abs(p);
    if a.x >= a.y && a.x >= a.z {
        return select(1, 0, p.x > 0.0);
    }
    if a.y >= a.z {
        return select(3, 2, p.y > 0.0);
    }
    return select(5, 4, p.z > 0.0);
}

// Tvary s vlastními stěnami (válec, jehlany) nesou číslo stěny v UV1.y, jinak 0.
fn face_of(local: vec3<f32>, tag: f32) -> i32 {
    if tag > 0.5 {
        return i32(tag + 0.5) - 1;
    }
    return face_index(local);
}

fn face_normal(face: i32) -> vec3<f32> {
    let axis = face / 2;
    let sign = 1.0 - 2.0 * f32(face % 2);
    return sign * vec3<f32>(f32(axis == 0), f32(axis == 1), f32(axis == 2));
}

// Pokrytí pruhem 0..1 s vyhlazenou hranou. `field` je poloha podél směru
// v periodách, `footprint` její změna na jeden pixel.
fn stripe_coverage(field: f32, width: f32, footprint: f32) -> f32 {
    let center = width * 0.5;
    let distance = abs(fract(field - center + 0.5) - 0.5);
    return clamp((center - distance) / max(footprint, 1e-5) + 0.5, 0.0, 1.0);
}

// Středisko kruhů při mapování přes sestavu (střed výchozí sestavy).
const ASSEMBLY_CENTRE: vec3<f32> = vec3<f32>(0.0, 1.0, 0.0);
// Musí odpovídat periodě fáze v jádře.
const PERIOD: f32 = 1024.0;

fn hash(cell: vec3<f32>) -> vec3<f32> {
    var p = fract(cell * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}

// Rozvinutí povrchu do roviny. Na bočních stěnách je vodorovná souřadnice
// x − z, takže vzor pokračuje z čela přes hranu na pravý bok stejně jako
// pruhy; horní a spodní stěna používají x, z.
fn unfold(p: vec3<f32>, face: i32) -> vec2<f32> {
    if face == 2 || face == 3 {
        return vec2<f32>(p.x, p.z);
    }
    return vec2<f32>(p.x - p.z, p.y);
}

// Poloha na stěně vůči jejímu středu – kruhy na objektu se šíří ze středu
// každé stěny.
fn on_face(p: vec3<f32>, face: i32) -> vec2<f32> {
    if face == 0 || face == 1 {
        return p.zy;
    }
    if face == 2 || face == 3 {
        return p.xz;
    }
    return p.xy;
}

// Bubliny: v každé buňce roviny jedna bublina náhodné velikosti a polohy,
// celé pole stoupá.
fn bubble_coverage(point: vec2<f32>, size: f32, phase: f32, footprint: f32) -> f32 {
    let q = point + vec2<f32>(0.37, 0.19 - phase);
    var cell = floor(q);
    let local = fract(q) - 0.5;
    // Po celé periodě fáze se buňky opakují, takže vzor neskočí.
    cell.y -= floor(cell.y / PERIOD) * PERIOD;
    let random = hash(vec3<f32>(cell, 7.0));
    let radius = size * 0.5 * (0.65 + 0.35 * random.x);
    // Posun jen tak velký, aby se bublina vešla do buňky.
    let centre = (random.yz - 0.5) * 2.0 * (0.5 - radius);
    let distance = length(local - centre);
    let edge = max(footprint, 1e-5);
    let disc = clamp((radius - distance) / edge + 0.5, 0.0, 1.0);
    let inner = clamp((radius * 0.72 - distance) / edge + 0.5, 0.0, 1.0);
    // Jasný obvod a slabší vnitřek.
    return disc - inner * 0.65;
}

// Bubliny na kouli: body prostorové mřížky stoupají koulí a ten, který je
// u povrchu, na něm vytvoří přesně kulatou bublinu. Nic se neroztahuje, nemá
// to švy a u okraje slupky bublina plynule vyrůstá a mizí.
const SPHERE_RADIUS: f32 = 0.5;

fn sphere_bubble_coverage(local: vec3<f32>, density: f32, size: f32, phase: f32, footprint: f32) -> f32 {
    let lift = vec3<f32>(0.0, phase, 0.0);
    let surface = normalize(local) * SPHERE_RADIUS * density;
    let shell = SPHERE_RADIUS * density;
    let base = floor(surface - lift);
    let edge = max(footprint, 1e-5);
    var coverage = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            for (var z = -1; z <= 1; z++) {
                var cell = base + vec3<f32>(f32(x), f32(y), f32(z));
                var wrapped = cell;
                wrapped.y -= floor(wrapped.y / PERIOD) * PERIOD;
                let random = hash(wrapped);
                let feature = cell + 0.5 + (random - 0.5) * 0.7 + lift;
                // Jak daleko od povrchu bod je (v buňkách).
                let depth = abs(length(feature) - shell);
                let grow = 1.0 - smoothstep(0.25, 0.5, depth);
                if grow <= 0.0 {
                    continue;
                }
                let radius = size * 0.5 * (0.65 + 0.35 * random.x) * grow;
                let distance = length(surface - normalize(feature) * shell);
                let disc = clamp((radius - distance) / edge + 0.5, 0.0, 1.0);
                let inner = clamp((radius * 0.72 - distance) / edge + 0.5, 0.0, 1.0);
                coverage = max(coverage, disc - inner * 0.65);
            }
        }
    }
    return coverage;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Lokální pozice vrcholu je uložená v UV kanálech meshe.
    let local = vec3<f32>(in.uv, in.uv_b.x);
    let along_object = dot(local, DIRECTION);
    // Přes sestavu se vzor rozkládá podle základního rozložení a s objektem se
    // pak hýbe; kdyby stál v prostoru, po otočení by se rozpadl.
    let rest = (stripes.rest * vec4<f32>(local, 1.0)).xyz;
    let along_world = dot(rest, DIRECTION);
    // Derivace se počítají mimo podmínky (požadavek WGSL).
    let footprint_object = fwidth(along_object);
    let footprint_world = fwidth(along_world);
    let radius_world = length(rest - ASSEMBLY_CENTRE);
    let ring_world = fwidth(radius_world);
    let pixel_object = length(fwidth(local));
    let pixel_world = length(fwidth(rest));

    let pbr_input = pbr_input_from_standard_material(in, is_front);
    var white = apply_pbr_lighting(pbr_input);
    white = main_pass_post_lighting_processing(pbr_input, white);

    let index = face_of(local, in.uv_b.y);
    let face = stripes.faces[index];
    let mapping = face.settings.w;
    let on_object = mapping < 1.5;
    let density = face.settings.x;
    let width = face.settings.y;
    let phase = face.settings.z;
    let effect = face.color.w;
    var coverage: f32;
    if effect < 0.5 {
        let along = select(along_world, along_object, on_object);
        let footprint = select(footprint_world, footprint_object, on_object);
        coverage = stripe_coverage(along * density - phase, width, footprint * density);
    } else if effect < 1.5 {
        let point = select(rest, local, on_object);
        let pixel = select(pixel_world, pixel_object, on_object);
        // Stěna, na kterou je v rozložení vidět (i když má objekt základ otočený).
        let normal = (stripes.rest * vec4<f32>(face_normal(index), 0.0)).xyz;
        let side = select(face_index(normal), index, on_object);
        let plane = unfold(point, side);
        coverage = bubble_coverage(plane * density, width, phase, pixel * density);
    } else if effect > 2.5 {
        coverage = sphere_bubble_coverage(local, density, width, phase, pixel_object * density);
    } else {
        let radius_object = length(on_face(local, index));
        let radius = select(radius_world, radius_object, on_object);
        let ring = select(ring_world, pixel_object, on_object);
        coverage = stripe_coverage(radius * density - phase, width, ring * density);
    }

    // Stěnu s vlastním shaderem kreslí jeho vlastní vrstva.
    if mapping > 2.5 {
        discard;
    }

    var out: FragmentOutput;
    if mapping < 0.5 {
        out.color = white;
    } else {
        out.color = vec4<f32>(mix(face.background.rgb, face.color.rgb, coverage), 1.0);
    }
    return out;
}
