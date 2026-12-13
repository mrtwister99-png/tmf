// Náhradní shader vlastního materiálu; `specialize` ho vždy nahradí.
@fragment
fn fragment() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
