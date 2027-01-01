//! Jádro TMS bez závislosti na GPU: projektová data, materiály, časová osa, stav editace,
//! čtení a zápis souboru, kamery a výběr paprskem.

pub mod align;
pub mod audio;
pub mod camera;
pub mod draft;
pub mod look;
pub mod material;
pub mod math;
pub mod primitive;
pub mod project;
pub mod ride;
pub mod scan;
pub mod session;
pub mod shader;
pub mod target;
pub mod timeline;

pub use align::Alignment;
pub use audio::{Analyzer, AudioState, Genre};
pub use draft::Draft;
pub use look::{Appearance, Look, Surface};
pub use material::{Effect, Face, Mapping, Material, ParamDef, Preset};
pub use math::{Pose, Xform};
pub use project::{Clip, Group, Keyframe, Object, Project, ProjectError, Projector, Shape};
pub use ride::{Change, Moment, Ride};
pub use scan::{ScanDraft, ScanMeshAsset, ScannedMesh};
pub use session::{GroupDelta, Mode, Place, Session};
pub use shader::{ColorSpec, ParamSpec, ShaderAsset, ShaderError};
pub use target::Target;
