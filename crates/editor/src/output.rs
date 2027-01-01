//! Obraz na skutečném projektoru: hledání displejů a druhé okno, které na
//! celé ploše ukazuje texturu projektorové kamery.

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::{
    CursorOptions, Monitor, MonitorSelection, OnMonitor, PresentMode, PrimaryMonitor,
    PrimaryWindow, WindowCloseRequested, WindowLevel, WindowMode, WindowPosition, WindowRef,
    WindowResolution,
};
use bevy::winit::WinitSettings;
use bevy_egui::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, vec2};
use bevy_egui::{EguiContext, EguiSchedule, EguiTextureHandle, EguiUserTextures};
use tms_core::camera::projector_ray;

use crate::actions::Editor;
use crate::align_ui;
use crate::scene::Views;

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct OutputPass;

#[derive(Component)]
pub struct OutputWindow;

#[derive(Component)]
pub struct OutputCamera;

/// Displej připojený k počítači.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub entity: Entity,
    /// Název od Windows (`\\.\DISPLAY2`); po znovupřipojení zůstává.
    pub name: String,
    pub size: UVec2,
    pub refresh_hz: Option<u32>,
    /// Je na něm okno editoru, takže na něj obraz nejde pustit.
    pub editor: bool,
}

impl Display {
    pub fn label(&self) -> String {
        let number = self.name.trim_start_matches(|c: char| !c.is_ascii_digit());
        let hz = self
            .refresh_hz
            .map_or_else(String::new, |hz| format!(" · {hz} Hz"));
        format!("Displej {number} · {}×{}{hz}", self.size.x, self.size.y)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Celá plocha displeje daného jména.
    Display(String),
    /// Zkušební okno na tomto počítači.
    Window,
}

#[derive(Default)]
pub struct Output {
    pub displays: Vec<Display>,
    /// Displej zvolený uživatelem; jinak první volný.
    pub chosen: Option<String>,
    /// Kde má obraz svítit; zůstává i po vytažení kabelu.
    pub wanted: Option<Place>,
    /// Otevřené okno a displej, na kterém je.
    shown: Option<(Entity, Option<Entity>)>,
    /// Testovací obrazec místo scény.
    pub pattern: bool,
    /// Projektor nesvítí, vše ostatní běží dál.
    pub blackout: bool,
    /// Převzít rozlišení projektoru do projektu.
    pub fit: bool,
}

/// Rada, když program projektor nevidí. Nejčastější důvod je režim
/// zobrazení: v Duplikovat hlásí Windows jediný displej.
pub const CONNECT_HINT: &str = "Projektor zapni, připoj kabelem a stiskni Win+P → Rozšířit. \
     V režimu Duplikovat nebo Jen obrazovka počítače hlásí Windows jediný displej \
     a program nemá kam svítit.";

impl Output {
    /// Co program o displejích ví; do hlášky, když projektor nevidí.
    pub fn seen(&self) -> String {
        if self.displays.is_empty() {
            return "Nevidím zatím žádný displej.".to_owned();
        }
        let list: Vec<String> = self
            .displays
            .iter()
            .map(|d| {
                if d.editor {
                    format!("{} (tento počítač)", d.label())
                } else {
                    d.label()
                }
            })
            .collect();
        format!("Vidím: {}", list.join(" · "))
    }

    /// Displej, na který půjde obraz.
    pub fn target(&self) -> Option<&Display> {
        let mut free = self.displays.iter().filter(|d| !d.editor);
        let chosen = free.clone().find(|d| Some(&d.name) == self.chosen.as_ref());
        chosen.or_else(|| free.next())
    }

    pub fn is_live(&self) -> bool {
        self.shown.is_some()
    }

    pub fn start(&mut self) -> Result<String, &'static str> {
        let Some(display) = self.target() else {
            return Err(CONNECT_HINT);
        };
        let (name, label) = (display.name.clone(), display.label());
        self.wanted = Some(Place::Display(name));
        self.fit = true;
        self.blackout = false;
        Ok(label)
    }
}

type Monitors<'w, 's> = Query<'w, 's, (Entity, &'static Monitor, Has<PrimaryMonitor>)>;

/// Displej, na kterém leží střed okna editoru.
fn editor_display(window: &Window, monitors: &Monitors) -> Option<Entity> {
    let WindowPosition::At(corner) = window.position else {
        return None;
    };
    let middle = corner + (window.physical_size() / 2).as_ivec2();
    monitors.iter().find_map(|(entity, monitor, _)| {
        let min = monitor.physical_position;
        let max = min + monitor.physical_size().as_ivec2();
        let inside = (min.x..max.x).contains(&middle.x) && (min.y..max.y).contains(&middle.y);
        inside.then_some(entity)
    })
}

type OnlyOutput = (With<OutputWindow>, Without<PrimaryWindow>);

/// Sleduje připojené displeje a podle nich otevírá a zavírá okno projektoru.
#[allow(clippy::too_many_arguments)]
pub fn sync(
    _main_thread: NonSendMarker,
    mut commands: Commands,
    mut editor: ResMut<Editor>,
    monitors: Monitors,
    mut main: Single<(&mut Window, Option<&OnMonitor>), With<PrimaryWindow>>,
    windows: Query<Entity, With<OutputWindow>>,
    cameras: Query<Entity, With<OutputCamera>>,
    mut settings: ResMut<WinitSettings>,
    mut started: Local<bool>,
) {
    let editor = &mut *editor;
    // Kde okno editoru stojí. Podle „hlavního“ displeje Windows to poznat
    // nelze: hlavní může být i projektor.
    let home = main
        .1
        .map(|m| m.0)
        .or_else(|| editor_display(&main.0, &monitors));
    let mut displays: Vec<Display> = monitors
        .iter()
        .map(|(entity, monitor, primary)| Display {
            entity,
            name: monitor.name.clone().unwrap_or_default(),
            size: monitor.physical_size(),
            refresh_hz: monitor
                .refresh_rate_millihertz
                .map(|mhz| (mhz + 500) / 1000),
            editor: home.map_or(primary, |home| home == entity),
        })
        .collect();
    displays.sort_by(|a, b| a.name.cmp(&b.name));

    let known = |list: &[Display], name: &str| list.iter().any(|d| d.name == name);
    if *started {
        let new = displays
            .iter()
            .find(|d| !d.editor && !known(&editor.output.displays, &d.name))
            .map(Display::label);
        if let Some(label) = new {
            editor.info(format!("Připojen {label}. Obraz pustíš tlačítkem nahoře."));
        }
    }
    *started |= !displays.is_empty();
    editor.output.displays = displays;

    // Kde má okno právě být; odpojený displej = nikde.
    let place = match &editor.output.wanted {
        Some(Place::Window) => Some(None),
        Some(Place::Display(name)) => editor
            .output
            .displays
            .iter()
            .find(|d| d.name == *name && !d.editor)
            .map(|d| Some((d.entity, d.size))),
        None => None,
    };
    let wanted_key = place.map(|p| p.map(|(entity, _)| entity));
    // Okno na zmizelém displeji by Windows přesunuly přes editor.
    if let Some((_, on)) = editor.output.shown
        && wanted_key != Some(on)
    {
        for entity in windows.iter().chain(&cameras) {
            commands.entity(entity).despawn();
        }
        editor.output.shown = None;
        if wanted_key.is_none() && editor.output.wanted.is_some() {
            editor.error("Projektor se odpojil. Až ho znovu připojíš, obraz se vrátí sám.");
        }
        return;
    }
    if let (None, Some(place)) = (editor.output.shown, place) {
        let window = commands.spawn((OutputWindow, window_at(place))).id();
        commands.entity(window).insert(CursorOptions {
            visible: place.is_none(),
            ..default()
        });
        commands.spawn((
            OutputCamera,
            Camera2d,
            Camera {
                clear_color: ClearColorConfig::Custom(Color::BLACK),
                ..default()
            },
            RenderTarget::Window(WindowRef::Entity(window)),
            RenderLayers::none(),
            EguiSchedule::new(OutputPass),
        ));
        editor.output.shown = Some((window, place.map(|(entity, _)| entity)));
    }

    // Obraz jde na projektor bod na bod, tedy v jeho rozlišení.
    if editor.output.fit {
        editor.output.fit = false;
        if let Some(Some((_, size))) = place
            && size.min_element() >= 16
        {
            let scale = (4096.0 / size.max_element() as f32).min(1.0);
            let size = (size.as_vec2() * scale).round().as_uvec2();
            editor.session.project.projector.resolution = size.to_array();
        }
    }

    // Takt udává projektor; dvě okna čekající na snímek by se brzdila. Okno
    // editoru nemusí mít fokus, aby obraz běžel naplno.
    let live = editor.output.is_live();
    let mode = if live {
        PresentMode::AutoNoVsync
    } else {
        PresentMode::default()
    };
    if main.0.present_mode != mode {
        main.0.present_mode = mode;
        *settings = if live {
            WinitSettings::continuous()
        } else {
            WinitSettings::default()
        };
        keep_awake(live);
    }
}

fn window_at(place: Option<(Entity, UVec2)>) -> Window {
    let base = Window {
        title: "TMS – projektor".into(),
        present_mode: PresentMode::AutoVsync,
        // Klávesy mají zůstat editoru.
        focused: false,
        ..default()
    };
    match place {
        Some((monitor, _)) => Window {
            mode: WindowMode::BorderlessFullscreen(MonitorSelection::Entity(monitor)),
            window_level: WindowLevel::AlwaysOnTop,
            decorations: false,
            skip_taskbar: true,
            ..base
        },
        None => Window {
            resolution: WindowResolution::new(960, 540),
            ..base
        },
    }
}

/// Křížek zkušebního okna nebo Alt+F4 vypne jen výstup. Kliknutí na plochu
/// projektoru nesmí editoru sebrat klávesy.
pub fn window_events(
    mut requests: MessageReader<WindowCloseRequested>,
    mut editor: ResMut<Editor>,
    output: Query<(Entity, &Window), OnlyOutput>,
    mut main: Single<&mut Window, With<PrimaryWindow>>,
) {
    for request in requests.read() {
        if output.contains(request.window) {
            editor.output.wanted = None;
        }
    }
    let on_projector = matches!(editor.output.wanted, Some(Place::Display(_)));
    if on_projector && output.iter().any(|(_, w)| w.focused) && !main.focused {
        main.focused = true;
    }
}

/// Dokud svítí projektor, nesmí počítač usnout ani zhasnout displeje.
#[cfg(windows)]
fn keep_awake(on: bool) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    const CONTINUOUS: u32 = 0x8000_0000;
    const SYSTEM_AND_DISPLAY: u32 = 0x1 | 0x2;
    let flags = CONTINUOUS | if on { SYSTEM_AND_DISPLAY } else { 0 };
    // SAFETY: funkce bere jen číslo; `sync` běží vždy na hlavním vlákně,
    // ke kterému se požadavek váže.
    unsafe { SetThreadExecutionState(flags) };
}

#[cfg(not(windows))]
fn keep_awake(_on: bool) {}

/// Obsah okna projektoru.
pub fn draw(
    mut context: Single<&mut EguiContext, With<OutputCamera>>,
    mut textures: ResMut<EguiUserTextures>,
    editor: Res<Editor>,
    views: Res<Views>,
) {
    let texture = textures.add_image(EguiTextureHandle::Strong(views.projector.clone()));
    let ctx = context.get_mut();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let area = ctx.viewport_rect();
    painter.rect_filled(area, 0.0, Color32::BLACK);
    if editor.output.blackout {
        return;
    }
    // Jiný poměr stran nechá černé okraje, obraz se nikdy nezdeformuje.
    let aspect = editor.session.project.projector.aspect();
    let width = area.width().min(area.height() * aspect);
    let image = Rect::from_center_size(area.center(), vec2(width, width / aspect));
    if editor.output.pattern {
        test_pattern(&painter, image, editor.session.project.projector.resolution);
        return;
    }
    painter.image(
        texture,
        image,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    if let Some(align) = &editor.align {
        align_ui::paint_points(&painter, image, align, true);
    }
}

/// Mřížka na ostření a kontrolu lichoběžníku: čtverce musí být čtverce a
/// rámeček celý vidět.
pub fn test_pattern(painter: &egui::Painter, image: Rect, [w, h]: [u32; 2]) {
    let line = |a: Pos2, b: Pos2, width: f32, color: Color32| {
        painter.line_segment([a, b], Stroke::new(width, color));
    };
    painter.rect_filled(image, 0.0, Color32::BLACK);
    let cell = image.height() / 12.0;
    let grey = Color32::from_gray(110);
    let centre = image.center();
    for i in 0..=(image.width() / cell / 2.0) as i32 {
        for x in [centre.x - i as f32 * cell, centre.x + i as f32 * cell] {
            line(
                Pos2::new(x, image.top()),
                Pos2::new(x, image.bottom()),
                1.0,
                grey,
            );
        }
    }
    for i in 0..=6 {
        for y in [centre.y - i as f32 * cell, centre.y + i as f32 * cell] {
            line(
                Pos2::new(image.left(), y),
                Pos2::new(image.right(), y),
                1.0,
                grey,
            );
        }
    }
    let white = Color32::WHITE;
    line(image.left_top(), image.right_bottom(), 1.0, white);
    line(image.right_top(), image.left_bottom(), 1.0, white);
    painter.circle_stroke(centre, cell * 5.0, Stroke::new(2.0, white));
    painter.rect_stroke(
        image,
        0.0,
        Stroke::new(4.0, Color32::from_rgb(255, 150, 30)),
        egui::StrokeKind::Inside,
    );
    let text = format!("TMS · {w}×{h}");
    let font = FontId::proportional(cell * 0.6);
    let at = centre + vec2(0.0, cell * 1.5);
    painter.text(at, Align2::CENTER_CENTER, text, font, white);
}

/// Bod pod kurzorem v souřadnicích obrazu −1..1.
pub fn to_ndc(image: Rect, p: Pos2) -> Vec2 {
    Vec2::new(
        (p.x - image.left()) / image.width() * 2.0 - 1.0,
        1.0 - (p.y - image.top()) / image.height() * 2.0,
    )
}

pub fn from_ndc(image: Rect, ndc: Vec2) -> Pos2 {
    Pos2::new(
        image.left() + (ndc.x + 1.0) * 0.5 * image.width(),
        image.top() + (1.0 - ndc.y) * 0.5 * image.height(),
    )
}

/// Nejbližší objekt, na který projektor daným místem obrazu svítí.
pub fn lit_object(editor: &Editor, ndc: Vec2) -> Option<(String, Vec3)> {
    let ray = projector_ray(&editor.session.project.projector, ndc);
    let (distance, id) = crate::ui::hit_object(&editor.session, ray)?;
    let object = editor.session.project.object(&id)?;
    let pose = editor.session.displayed_pose(object);
    let world = ray.origin + ray.direction * distance;
    let local = pose.rotation.inverse() * (world - pose.position) / pose.scale;
    Some((id, local))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(name: &str, editor: bool) -> Display {
        Display {
            entity: Entity::PLACEHOLDER,
            name: name.into(),
            size: UVec2::new(1920, 1080),
            refresh_hz: Some(60),
            editor,
        }
    }

    #[test]
    fn the_picture_never_goes_over_the_editor() {
        let mut output = Output {
            displays: vec![display("\\\\.\\DISPLAY1", true)],
            ..Output::default()
        };
        assert!(output.start().is_err());
        assert_eq!(output.wanted, None);
        output.chosen = Some("\\\\.\\DISPLAY1".into());
        output.displays.push(display("\\\\.\\DISPLAY2", false));
        output.displays.push(display("\\\\.\\DISPLAY3", false));
        assert_eq!(output.start().unwrap(), "Displej 2 · 1920×1080 · 60 Hz");
        output.chosen = Some("\\\\.\\DISPLAY3".into());
        output.start().unwrap();
        assert_eq!(
            output.wanted,
            Some(Place::Display("\\\\.\\DISPLAY3".into()))
        );
    }

    #[test]
    fn picture_coordinates_round_trip() {
        let image = Rect::from_min_max(Pos2::new(10.0, 20.0), Pos2::new(210.0, 120.0));
        assert_eq!(to_ndc(image, image.left_top()), Vec2::new(-1.0, 1.0));
        let p = Pos2::new(60.0, 95.0);
        assert!(from_ndc(image, to_ndc(image, p)).distance(p) < 1e-3);
    }
}
