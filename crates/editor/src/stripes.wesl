// Efekt „Pruhy“. Syntaxe WGSL; `import` je rozšíření WESL, které Bevy 0.20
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
    // Barva pruhu a pozadí v lineárním prostoru.
    color: vec4<f32>,
    background: vec4<f32>,
    // x: pruhů na metr, y: šířka pruhu (podíl periody), z: fáze (0..1),
    // w: mapování – 0 bez efektu, 1 na objektu, 2 přes sestavu.
    settings: vec4<f32>,
}

struct Stripes {
    // Pořadí stěn: +X, −X, +Y, −Y, +Z, −Z.
    faces: array<FaceEffect, 6>,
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

// Pokrytí pruhem 0..1 s vyhlazenou hranou. `field` je poloha podél směru
// v periodách, `footprint` její změna na jeden pixel.
fn stripe_coverage(field: f32, width: f32, footprint: f32) -> f32 {
    let center = width * 0.5;
    let distance = abs(fract(field - center + 0.5) - 0.5);
    return clamp((center - distance) / max(footprint, 1e-5) + 0.5, 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Lokální pozice vrcholu je uložená v UV kanálech meshe.
    let local = vec3<f32>(in.uv, in.uv_b.x);
    let along_object = dot(local, DIRECTION);
    let along_world = dot(in.world_position.xyz, DIRECTION);
    // Derivace se počítají mimo podmínky (požadavek WGSL).
    let footprint_object = fwidth(along_object);
    let footprint_world = fwidth(along_world);

    let pbr_input = pbr_input_from_standard_material(in, is_front);
    var white = apply_pbr_lighting(pbr_input);
    white = main_pass_post_lighting_processing(pbr_input, white);

    let face = stripes.faces[face_index(local)];
    let mapping = face.settings.w;
    let on_object = mapping < 1.5;
    let along = select(along_world, along_object, on_object);
    let footprint = select(footprint_world, footprint_object, on_object);
    let density = face.settings.x;
    let coverage = stripe_coverage(
        along * density - face.settings.z,
        face.settings.y,
        footprint * density,
    );

    var out: FragmentOutput;
    if mapping < 0.5 {
        out.color = white;
    } else {
        out.color = vec4<f32>(mix(face.background.rgb, face.color.rgb, coverage), 1.0);
    }
    return out;
}
