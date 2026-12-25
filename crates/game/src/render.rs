//! Draws everything: prints into maps of the snow, then cat, land and sky in one
//! pass, then that picture on to the window. Bevy supplies the window, the device
//! and the pipeline cache; no Bevy materials are used.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use bevy::ecs::schedule::{ScheduleBuildSettings, ScheduleLabel};
use bevy::math::{Affine3A, vec3};
use bevy::mesh::VertexBufferLayout;
use bevy::prelude::*;
use bevy::render::camera::{CameraRenderGraph, ExtractedCamera};
use bevy::render::render_resource::binding_types::*;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::texture::TextureCache;
use bevy::render::view::ViewTarget;
use bevy::render::{Extract, ExtractSchedule, RenderApp, RenderStartup};
use bytemuck::{Pod, Zeroable};
use half::f16;
use yulecat_world::ground::{self, Grounds};
use yulecat_world::buildings::Building;
use yulecat_world::cat_mesh;
use yulecat_world::clipmap::{self, Clipmap};
use yulecat_world::prints::{CAPACITY, Kind, Print, wear};
use yulecat_world::rig::{self, BONES};
use yulecat_world::scare::Household;
use yulecat_world::stage::Prop;
use yulecat_world::terrain::Terrain;

use crate::{page, powder, props};

const SAMPLES: u32 = 4;
const COLOUR: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
const PRINTS: TextureFormat = TextureFormat::Rg16Float;
const NEAR: f32 = 0.2;

/// Print maps: metres across, texels across.
const FINE: [f32; 2] = [64.0, 2048.0];
const COARSE: [f32; 2] = [512.0, 1024.0];

/// The most rows of pixels drawn, and shells of fur when still and at a sprint,
/// for each picture quality: full, lighter, lightest.
const QUALITY: [(f32, [f32; 2]); 3] = [(1080.0, [32.0, 8.0]), (900.0, [22.0, 8.0]), (720.0, [14.0, 6.0])];

/// Walls and roof of a building, then a church's tower and spire.
const BLOCK_VERTICES: u32 = 78;

/// Four strands to each vertex of the skin, of three bends each.
const STRAND_VERTICES: u32 = 4 * 3 * 6;

/// The ends of the bars that cast the cat's shadow: place at rest, radius, bone.
type End = (Vec3, f32, usize);
const SOLID: [[End; 2]; 14] = {
    use rig::*;
    const fn left(p: Vec3) -> Vec3 {
        vec3(-p.x, p.y, p.z)
    }
    let [shoulder, elbow, _] = FORE_AT;
    let [hip, knee, hock, _] = HIND_AT;
    let (fore, hind) = (vec3(0.7, 0.1, -2.35), vec3(0.7, 0.1, 2.05));
    [
        [(vec3(0.0, 3.6, -1.9), 1.2, CHEST), (vec3(0.0, 3.8, 0.3), 1.05, LOIN)],
        [(vec3(0.0, 3.9, 0.3), 1.05, LOIN), (vec3(0.0, 3.85, 2.2), 1.05, PELVIS)],
        [(vec3(0.0, 4.0, -2.2), 1.2, CHEST), (vec3(0.0, 5.3, -4.2), 0.75, HEAD)],
        [(shoulder, 0.5, FORE + 3), (elbow, 0.4, FORE + 3)],
        [(elbow, 0.4, FORE + 4), (fore, 0.28, FORE + 5)],
        [(left(shoulder), 0.5, FORE), (left(elbow), 0.4, FORE)],
        [(left(elbow), 0.4, FORE + 1), (left(fore), 0.28, FORE + 2)],
        [(hip, 0.8, HIND + 4), (knee, 0.5, HIND + 4)],
        [(knee, 0.45, HIND + 5), (hock, 0.28, HIND + 5)],
        [(left(hip), 0.8, HIND), (left(knee), 0.5, HIND)],
        [(left(knee), 0.45, HIND + 1), (left(hock), 0.28, HIND + 1)],
        [(hock, 0.28, HIND + 6), (hind, 0.28, HIND + 7)],
        [(left(hock), 0.28, HIND + 2), (left(hind), 0.28, HIND + 3)],
        [(TAIL_AT[0], 0.45, TAIL), (TAIL_AT[4], 0.5, TAIL + 3)],
    ]
};

/// What to draw this frame.
#[derive(Resource, Clone, Default)]
pub struct Scene {
    pub now: f64,
    pub eye: Vec3,
    pub look: Vec3,
    pub fov: f32,
    pub cat: Vec3,
    /// Right, up and back.
    pub cat_axes: Mat3,
    /// From the cat at rest to where it is now, around `cat` but not turned.
    pub bones: Vec<Affine3A>,
    /// Fur on end, eyes wide, jaw open, eyelids shut.
    pub mood: [f32; 4],
    pub powder: Vec<[f32; 6]>,
    pub wind: f32,
    pub sway: f32,
    pub bounding: f32,
    pub prints: Vec<Print>,
    /// How the picture streaks at speed; 0 is not at all.
    pub smear: f32,
    /// The way the cat is running.
    pub towards: Vec3,
    /// The house that can be looked into, and everyone in it.
    pub props: Vec<Prop>,
    /// From the room to the world.
    pub light: Light,
    /// The picture is taken from inside the room, where the cat is only an eye.
    pub inside: bool,
    /// How much to draw: an index into the qualities, 0 the fullest.
    pub quality: usize,
}

impl Scene {
    fn quality(&self) -> (f32, [f32; 2]) {
        QUALITY[self.quality.min(QUALITY.len() - 1)]
    }
}

/// How many roars at once can have windows lit.
pub const ROARS: usize = 8;

/// What the lit house, the roar and the hour add to the night.
#[derive(Clone, Copy, Default)]
pub struct Light {
    /// The lamp in the room and how bright it is.
    pub lamp: Vec4,
    /// The middle of the window and how much light leaves it.
    pub pane: Vec4,
    /// Out of the window.
    pub out: Vec3,
    /// Where the cat's eye throws its amber light, and how strongly.
    pub stare: Vec4,
    /// Where a roar began, x and z, how far it has rolled and how loud it still is.
    pub roar: Vec4,
    /// The hour, in minutes after midnight. The sky is worked out from it.
    pub hour: f32,
    /// Every roar that may still have windows lit: x and z, seconds since, and metres
    /// it rolls in one. All nothing where there is none.
    pub woken: [Vec4; ROARS],
}

/// Size of the last picture drawn, for the game to read.
#[derive(Resource, Clone, Default)]
pub struct Rendered(Arc<[AtomicU32; 2]>);

impl Rendered {
    /// Nothing until every shader has compiled and a picture is out.
    pub fn size(&self) -> Option<[u32; 2]> {
        let size = [0, 1].map(|i| self.0[i].load(Ordering::Relaxed));
        (size[0] > 0).then_some(size)
    }
}

/// Parts to leave out and limits to set, from the page's address.
#[derive(Resource, Clone)]
struct Options {
    height: Option<f32>,
    shells: Option<f32>,
    prints: bool,
    terrain: bool,
    buildings: bool,
    sky: bool,
}

pub struct SnowPlugin {
    map: Map,
}

/// Map data on its way to the GPU.
#[derive(Resource, Clone)]
struct Map {
    size: UVec2,
    cell: f32,
    step: f32,
    heights: Arc<Vec<u16>>,
    slopes: Arc<Vec<u8>>,
    clipmap: Arc<Clipmap>,
    buildings: Arc<Vec<Block>>,
    /// A layer of trodden paths for each village, and where each is.
    paths: Arc<Vec<u8>>,
    villages: [[f32; 4]; VILLAGES],
    /// Where snow is dug out round the lit houses: middle, level, and 1 if used.
    dug: [[f32; 4]; DIGS],
}

/// As many as `terrain.wgsl` has room for.
const VILLAGES: usize = 8;
const DIGS: usize = 12;

/// One building as the GPU sees it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    /// The lowest snow around it, and its heading.
    place: [f32; 4],
    /// Width and length, then height of walls and ridge over that snow.
    size: [f32; 4],
    /// Shade of grey, which [`Kind`] it is, and how far its floor is above that snow.
    extra: [f32; 3],
}

impl Block {
    fn new(i: usize, b: &Building) -> Self {
        let [width, length, wall, ridge] = b.kind.size();
        let sunk = b.floor - b.foot;
        Self {
            place: [b.x, b.foot, b.z, b.yaw],
            size: [width, length, wall + sunk, ridge + sunk],
            // Neighbours differ a little, or a row of them runs together.
            extra: [0.8 + 0.4 * (i as f32 * 0.618).fract(), b.kind as u32 as f32, sunk],
        }
    }
}

impl SnowPlugin {
    /// `homes` are drawn from their props, so their grey boxes are left out.
    pub fn new(terrain: &Terrain, homes: &[Household], grounds: &[Grounds]) -> Self {
        assert!(grounds.len() <= VILLAGES);
        let mut villages = [[0.0; 4]; VILLAGES];
        for (at, g) in villages.iter_mut().zip(grounds) {
            *at = [g.x, g.z, ground::TILE as f32 * ground::TEXEL, 0.0];
        }
        assert!(terrain.buildings.dug.len() <= DIGS);
        let mut dug = [[0.0; 4]; DIGS];
        for (at, d) in dug.iter_mut().zip(&terrain.buildings.dug) {
            *at = [d.x, d.z, d.y, 1.0];
        }
        Self {
            map: Map {
                size: UVec2::new(terrain.width as u32, terrain.height as u32),
                cell: terrain.cell,
                step: terrain.step,
                heights: Arc::new(terrain.samples.clone()),
                slopes: Arc::new(slopes(terrain)),
                clipmap: Arc::new(Clipmap::new(terrain)),
                paths: Arc::new(grounds.iter().flat_map(|g| g.trod.iter().copied()).collect()),
                villages,
                dug,
                buildings: Arc::new(
                    terrain
                        .buildings
                        .all
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| homes.iter().all(|home| home.house != *i))
                        .map(|(i, b)| Block::new(i, b))
                        .collect(),
                ),
            },
        }
    }
}

/// Slope east and south at each sample, with every mip level after it.
fn slopes(terrain: &Terrain) -> Vec<u8> {
    let (mut w, mut h) = (terrain.width, terrain.height);
    let at = |x: usize, y: usize| terrain.samples[y * w + x] as f32;
    let scale = terrain.step / terrain.cell;
    let mut level: Vec<[f32; 2]> = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(1), (x + 1).min(w - 1));
            let (y0, y1) = (y.saturating_sub(1), (y + 1).min(h - 1));
            level.push([
                (at(x1, y) - at(x0, y)) * scale / (x1 - x0) as f32,
                (at(x, y1) - at(x, y0)) * scale / (y1 - y0) as f32,
            ]);
        }
    }
    let mut out = Vec::with_capacity(w * h * 6);
    loop {
        for v in &level {
            out.extend_from_slice(bytemuck::bytes_of(&v.map(f16::from_f32)));
        }
        if w == 1 && h == 1 {
            return out;
        }
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = Vec::with_capacity(nw * nh);
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0.0; 2];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let v = level[(y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)];
                    sum = [sum[0] + v[0] * 0.25, sum[1] + v[1] * 0.25];
                }
                next.push(sum);
            }
        }
        (level, w, h) = (next, nw, nh);
    }
}

#[derive(Resource, Clone)]
struct Shaders {
    terrain: Handle<Shader>,
    building: Handle<Shader>,
    props: Handle<Shader>,
    print: Handle<Shader>,
    fur: Handle<Shader>,
    powder: Handle<Shader>,
    sky: Handle<Shader>,
    present: Handle<Shader>,
}

#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash, Default)]
struct Night;

impl Plugin for SnowPlugin {
    fn build(&self, app: &mut App) {
        let mut assets = app.world_mut().resource_mut::<Assets<Shader>>();
        macro_rules! shader {
            ($file:literal) => {
                assets.add(Shader::from_wgsl(
                    concat!(include_str!("shaders/common.wgsl"), include_str!(concat!("shaders/", $file))),
                    $file,
                ))
            };
        }
        let shaders = Shaders {
            terrain: shader!("terrain.wgsl"),
            building: shader!("building.wgsl"),
            props: shader!("props.wgsl"),
            print: shader!("print.wgsl"),
            fur: shader!("fur.wgsl"),
            powder: shader!("powder.wgsl"),
            sky: shader!("sky.wgsl"),
            present: assets
                .add(Shader::from_wgsl(include_str!("shaders/present.wgsl"), "present.wgsl")),
        };
        let shown = |name: &str| page::param(name).as_deref() != Some("0");
        let options = Options {
            height: page::param("height").and_then(|v| v.parse().ok()).map(|h: f32| h.max(90.0)),
            shells: page::param("shells").and_then(|v| v.parse().ok()),
            prints: shown("prints"),
            terrain: shown("terrain"),
            buildings: shown("buildings"),
            sky: shown("sky"),
        };
        let rendered = Rendered::default();
        app.init_resource::<Scene>()
            .insert_resource(rendered.clone())
            .add_systems(Startup, |mut commands: Commands| {
                // The projection goes unused, but Bevy skips cameras without one.
                commands.spawn((
                    Camera::default(),
                    Projection::default(),
                    CameraRenderGraph::new(Night),
                    Msaa::Off,
                ));
            });

        let mut night = Schedule::new(Night);
        night.set_build_settings(ScheduleBuildSettings {
            auto_insert_apply_deferred: false,
            ..default()
        });
        night.add_systems(draw);
        app.sub_app_mut(RenderApp)
            .insert_resource(shaders)
            .insert_resource(options)
            .insert_resource(rendered)
            .insert_resource(self.map.clone())
            .init_resource::<Scene>()
            .add_schedule(night)
            .add_systems(RenderStartup, setup)
            .add_systems(ExtractSchedule, |main: Extract<Res<Scene>>, mut scene: ResMut<Scene>| {
                scene.clone_from(&main);
            });
    }
}

/// Matches `Frame` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    clip_from_relative: Mat4,
    camera: Vec4,
    camera_right: Vec4,
    camera_up: Vec4,
    camera_forward: Vec4,
    moon: Vec4,
    map: Vec4,
    focus: Vec4,
    fine: Vec4,
    coarse: Vec4,
    cat: Vec4,
    cat_right: Vec4,
    cat_up: Vec4,
    cat_back: Vec4,
    motion: Vec4,
    mood: Vec4,
    lamp: Vec4,
    pane: Vec4,
    out: Vec4,
    stare: Vec4,
    roar: Vec4,
    hour: Vec4,
    woken: [Vec4; ROARS],
    bones: [Vec4; BONES * 3],
    solid: [Vec4; SOLID.len() * 2],
    levels: [Vec4; 16],
}

/// Matches `Smear` in present.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Smear {
    towards: Vec2,
    amount: f32,
    aspect: f32,
    cat: Vec4,
}

/// One print as the GPU sees it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Stamp {
    place: Vec4,
    wear: Vec4,
}

#[derive(Resource)]
struct Gpu {
    frame: Buffer,
    stamps: Buffer,
    land_indices: Buffer,
    cat_vertices: Buffer,
    cat_indices: Buffer,
    cat_index_count: u32,
    cat_vertex_count: u32,
    fine: TextureView,
    coarse: TextureView,
    sampler: Sampler,
    only_frame: BindGroup,
    everything: BindGroup,
    present_layout: BindGroupLayoutDescriptor,
    terrain: CachedRenderPipelineId,
    stamp_fine: CachedRenderPipelineId,
    stamp_coarse: CachedRenderPipelineId,
    fur: CachedRenderPipelineId,
    strands: CachedRenderPipelineId,
    powder: CachedRenderPipelineId,
    powder_places: Buffer,
    building: CachedRenderPipelineId,
    blocks: Buffer,
    props: CachedRenderPipelineId,
    shapes: Buffer,
    /// Where each shape begins and ends in `shapes`.
    shape_ranges: [Range<u32>; 5],
    pieces: Buffer,
    smear: Buffer,
    sky: CachedRenderPipelineId,
    /// Made once the window's format is known.
    present: Option<(TextureFormat, CachedRenderPipelineId)>,
}

fn setup(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
    shaders: Res<Shaders>,
    map: Res<Map>,
) {
    let buffer = |label, contents: &[u8], usage| {
        device.create_buffer_with_data(&BufferInitDescriptor { label: Some(label), contents, usage })
    };
    let empty = |label, size, usage| {
        device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    };
    let frame = empty("frame", size_of::<Frame>() as u64, BufferUsages::UNIFORM);
    // Craters are listed twice, once for each map.
    let stamps = empty("prints", (2 * CAPACITY * size_of::<Stamp>()) as u64, BufferUsages::VERTEX);

    let powder_places =
        empty("powder", (powder::MOST * size_of::<[f32; 6]>()) as u64, BufferUsages::VERTEX);

    let (vertices, mut indices) = cat_mesh::build();
    let words: Vec<u32> = vertices.iter().flat_map(|v| v.words()).collect();
    let cat_index_count = indices.len() as u32;
    // Buffers are filled four bytes at a time.
    indices.resize(indices.len().next_multiple_of(2), 0);

    let extent = |size: UVec2| Extent3d {
        width: size.x,
        height: size.y,
        depth_or_array_layers: 1,
    };
    let filled = |label, format, mip_level_count, data: &[u8]| {
        device
            .create_texture_with_data(
                &queue,
                &TextureDescriptor {
                    label: Some(label),
                    size: extent(map.size),
                    mip_level_count,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                TextureDataOrder::LayerMajor,
                data,
            )
            .create_view(&default())
    };
    let heights =
        filled("heights", TextureFormat::R16Uint, 1, bytemuck::cast_slice(map.heights.as_slice()));
    let mips = map.size.max_element().ilog2() + 1;
    let slopes = filled("slopes", TextureFormat::Rg16Float, mips, &map.slopes);
    let paths = device
        .create_texture_with_data(
            &queue,
            &TextureDescriptor {
                label: Some("paths"),
                size: Extent3d {
                    width: ground::TILE as u32,
                    height: ground::TILE as u32,
                    depth_or_array_layers: (map.paths.len() / (ground::TILE * ground::TILE)) as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::R8Unorm,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::LayerMajor,
            &map.paths,
        )
        .create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..default()
        });
    let villages = buffer("villages", bytemuck::cast_slice(&map.villages), BufferUsages::UNIFORM);
    let dug = buffer("dug", bytemuck::cast_slice(&map.dug), BufferUsages::UNIFORM);
    let print_map = |label, texels: f32| {
        device
            .create_texture(&TextureDescriptor {
                label: Some(label),
                size: extent(UVec2::splat(texels as u32)),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: PRINTS,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&default())
    };
    let fine = print_map("fine prints", FINE[1]);
    let coarse = print_map("coarse prints", COARSE[1]);
    let sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("smooth clamp"),
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        ..default()
    });

    let both = ShaderStages::VERTEX_FRAGMENT;
    let frame_layout = BindGroupLayoutDescriptor::new(
        "frame",
        &BindGroupLayoutEntries::single(both, uniform_buffer_sized(false, None)),
    );
    let full_layout = BindGroupLayoutDescriptor::new(
        "land",
        &BindGroupLayoutEntries::sequential(
            both,
            (
                uniform_buffer_sized(false, None),
                texture_2d(TextureSampleType::Uint),
                texture_2d(TextureSampleType::Float { filterable: true }),
                binding_types::sampler(SamplerBindingType::Filtering),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                uniform_buffer_sized(false, None),
                uniform_buffer_sized(false, None),
            ),
        ),
    );
    let present_layout = BindGroupLayoutDescriptor::new(
        "present",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                binding_types::sampler(SamplerBindingType::Filtering),
                uniform_buffer_sized(false, None),
            ),
        ),
    );
    let only_frame = device.create_bind_group(
        "frame",
        &cache.get_bind_group_layout(&frame_layout),
        &BindGroupEntries::single(frame.as_entire_binding()),
    );
    let everything = device.create_bind_group(
        "land",
        &cache.get_bind_group_layout(&full_layout),
        &BindGroupEntries::sequential((
            frame.as_entire_binding(),
            &heights,
            &slopes,
            &sampler,
            &fine,
            &coarse,
            &paths,
            villages.as_entire_binding(),
            dug.as_entire_binding(),
        )),
    );

    let scene = |label: &'static str, layout: &BindGroupLayoutDescriptor, shader: &Handle<Shader>| {
        let mut p = pipeline(label, layout, shader, COLOUR);
        p.multisample.count = SAMPLES;
        p.depth_stencil = Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Greater),
            stencil: default(),
            bias: default(),
        });
        p
    };

    let mut terrain = scene("terrain", &full_layout, &shaders.terrain);
    terrain.primitive.cull_mode = Some(Face::Back);

    let mut building = scene("buildings", &frame_layout, &shaders.building);
    building.primitive.cull_mode = Some(Face::Back);
    building.vertex.buffers = vec![VertexBufferLayout::from_vertex_formats(
        VertexStepMode::Instance,
        [VertexFormat::Float32x4, VertexFormat::Float32x4, VertexFormat::Float32x3],
    )];

    let mut props = scene("props", &frame_layout, &shaders.props);
    props.primitive.cull_mode = Some(Face::Back);
    let mut pieces = VertexBufferLayout::from_vertex_formats(
        VertexStepMode::Instance,
        [VertexFormat::Float32x4; 5].into_iter().chain([VertexFormat::Float32]),
    );
    for attribute in &mut pieces.attributes {
        attribute.shader_location += 2;
    }
    props.vertex.buffers = vec![
        VertexBufferLayout::from_vertex_formats(
            VertexStepMode::Vertex,
            [VertexFormat::Float32x3, VertexFormat::Float32x3],
        ),
        pieces,
    ];
    let (shapes, shape_ranges) = props::meshes();

    let mut fur = scene("fur", &frame_layout, &shaders.fur);
    fur.primitive.cull_mode = Some(Face::Back);
    fur.multisample.alpha_to_coverage_enabled = true;
    fur.vertex.buffers = vec![VertexBufferLayout::from_vertex_formats(
        VertexStepMode::Vertex,
        [
            VertexFormat::Float32x3,
            VertexFormat::Float32x3,
            VertexFormat::Float32x3,
            VertexFormat::Float32x2,
            VertexFormat::Uint8x4,
            VertexFormat::Unorm8x4,
        ],
    )];

    // The same skin, but each vertex is an instance that grows strands.
    let mut strands = fur.clone();
    strands.label = Some("strands".into());
    strands.primitive.cull_mode = None;
    strands.multisample.alpha_to_coverage_enabled = false;
    strands.vertex.entry_point = Some(Cow::Borrowed("strand"));
    strands.vertex.buffers[0].step_mode = VertexStepMode::Instance;
    strands.fragment.as_mut().unwrap().entry_point = Some(Cow::Borrowed("strand_fragment"));

    let mut sky = scene("sky", &frame_layout, &shaders.sky);
    let depth = sky.depth_stencil.as_mut().unwrap();
    depth.depth_write_enabled = Some(false);
    depth.depth_compare = Some(CompareFunction::GreaterEqual);

    let mut powder = scene("powder", &frame_layout, &shaders.powder);
    powder.primitive.topology = PrimitiveTopology::TriangleStrip;
    powder.depth_stencil.as_mut().unwrap().depth_write_enabled = Some(false);
    powder.fragment.as_mut().unwrap().targets[0].as_mut().unwrap().blend =
        Some(BlendState::ALPHA_BLENDING);
    powder.vertex.buffers = vec![VertexBufferLayout::from_vertex_formats(
        VertexStepMode::Instance,
        [VertexFormat::Float32x4, VertexFormat::Float32x2],
    )];

    let stamp = |label, coarse| {
        let mut p = pipeline(label, &frame_layout, &shaders.print, PRINTS);
        p.primitive.topology = PrimitiveTopology::TriangleStrip;
        p.vertex.constants = vec![("COARSE".into(), f64::from(u8::from(coarse)))];
        p.vertex.buffers = vec![VertexBufferLayout::from_vertex_formats(
            VertexStepMode::Instance,
            [VertexFormat::Float32x4, VertexFormat::Float32x4],
        )];
        // Where prints overlap, the deeper one wins.
        let deepest = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Max,
        };
        let target = p.fragment.as_mut().unwrap().targets[0].as_mut().unwrap();
        target.blend = Some(BlendState { color: deepest, alpha: deepest });
        p
    };

    commands.insert_resource(Gpu {
        terrain: cache.queue_render_pipeline(terrain),
        fur: cache.queue_render_pipeline(fur),
        strands: cache.queue_render_pipeline(strands),
        powder: cache.queue_render_pipeline(powder),
        powder_places,
        building: cache.queue_render_pipeline(building),
        blocks: buffer("buildings", bytemuck::cast_slice(&map.buildings), BufferUsages::VERTEX),
        props: cache.queue_render_pipeline(props),
        shapes: buffer("shapes", bytemuck::cast_slice(&shapes), BufferUsages::VERTEX),
        shape_ranges,
        pieces: empty(
            "props",
            (props::MOST * size_of::<props::Piece>()) as u64,
            BufferUsages::VERTEX,
        ),
        smear: empty("smear", size_of::<Smear>() as u64, BufferUsages::UNIFORM),
        sky: cache.queue_render_pipeline(sky),
        stamp_fine: cache.queue_render_pipeline(stamp("fine prints", false)),
        stamp_coarse: cache.queue_render_pipeline(stamp("coarse prints", true)),
        present: None,
        frame,
        stamps,
        land_indices: buffer(
            "land indices",
            bytemuck::cast_slice(&map.clipmap.indices),
            BufferUsages::INDEX,
        ),
        cat_vertices: buffer("cat", bytemuck::cast_slice(&words), BufferUsages::VERTEX),
        cat_indices: buffer("cat indices", bytemuck::cast_slice(&indices), BufferUsages::INDEX),
        cat_index_count,
        cat_vertex_count: vertices.len() as u32,
        fine,
        coarse,
        sampler,
        only_frame,
        everything,
        present_layout,
    });
}

fn pipeline(
    label: &'static str,
    layout: &BindGroupLayoutDescriptor,
    shader: &Handle<Shader>,
    format: TextureFormat,
) -> RenderPipelineDescriptor {
    RenderPipelineDescriptor {
        label: Some(label.into()),
        layout: vec![layout.clone()],
        vertex: VertexState {
            shader: shader.clone(),
            entry_point: Some(Cow::Borrowed("vertex")),
            ..default()
        },
        fragment: Some(FragmentState {
            shader: shader.clone(),
            entry_point: Some(Cow::Borrowed("fragment")),
            targets: vec![Some(ColorTargetState {
                format,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    }
}


#[allow(clippy::too_many_arguments)]
fn draw(
    view: ViewQuery<(&ExtractedCamera, &ViewTarget)>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
    shaders: Res<Shaders>,
    options: Res<Options>,
    map: Res<Map>,
    scene: Res<Scene>,
    rendered: Res<Rendered>,
    gpu: Option<ResMut<Gpu>>,
    mut textures: ResMut<TextureCache>,
    mut ctx: RenderContext,
) {
    let (camera, target) = view.into_inner();
    let (Some(mut gpu), Some(window), Some(format)) =
        (gpu, camera.physical_target_size, target.out_texture_view_format())
    else {
        return;
    };
    let present = match gpu.present {
        Some((known, id)) if known == format => id,
        _ => {
            let p = pipeline("present", &gpu.present_layout, &shaders.present, format);
            let id = cache.queue_render_pipeline(p);
            gpu.present = Some((format, id));
            id
        }
    };
    let ids = [gpu.terrain, gpu.fur, gpu.strands, gpu.powder, gpu.building, gpu.props, gpu.sky, gpu.stamp_fine, gpu.stamp_coarse, present];
    let [Some(terrain), Some(fur), Some(strands), Some(powder), Some(building), Some(prop), Some(sky), Some(stamp_fine), Some(stamp_coarse), Some(present)] =
        ids.map(|id| cache.get_render_pipeline(id))
    else {
        return;
    };

    // Large windows get a smaller picture, stretched to fit.
    let shrink = (options.height.unwrap_or(scene.quality().0) / window.y as f32).min(1.0);
    let size = (window.as_vec2() * shrink).round().as_uvec2().max(UVec2::ONE);

    let frame = frame(&scene, &options, &map, size);
    queue.write_buffer(&gpu.frame, 0, bytemuck::bytes_of(&frame));
    let levels = clipmap::levels([frame.focus.x, frame.focus.y]);
    let draws = map.clipmap.visible(&levels, &planes(&frame));

    let (stamps, fine_count) = stamps(&scene, &options);
    queue.write_buffer(&gpu.stamps, 0, bytemuck::cast_slice(&stamps));
    queue.write_buffer(&gpu.powder_places, 0, bytemuck::cast_slice(&scene.powder));
    let (pieces, piece_ranges) = props::pieces(&scene.props, Affine3A::IDENTITY, scene.eye);
    queue.write_buffer(&gpu.pieces, 0, bytemuck::cast_slice(&pieces));
    let clear = |view| {
        Some(RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load: LoadOp::Clear(default()), store: StoreOp::Store },
        })
    };
    for (label, map, pipeline, range) in [
        ("fine prints", &gpu.fine, stamp_fine, 0..fine_count),
        ("coarse prints", &gpu.coarse, stamp_coarse, fine_count..stamps.len() as u32),
    ] {
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[clear(map)],
            ..default()
        });
        if !range.is_empty() {
            pass.set_render_pipeline(pipeline);
            pass.set_bind_group(0, &gpu.only_frame, &[]);
            pass.set_vertex_buffer(0, gpu.stamps.slice(..));
            pass.draw(0..4, range);
        }
    }

    let device = ctx.render_device().clone();
    let mut picture = |label, format, sample_count, usage| {
        let descriptor = TextureDescriptor {
            label: Some(label),
            size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count,
            dimension: TextureDimension::D2,
            format,
            usage: usage | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        };
        textures.get(&device, descriptor).default_view
    };
    let smooth = picture("picture", COLOUR, 1, TextureUsages::TEXTURE_BINDING);
    let samples = picture("samples", COLOUR, SAMPLES, TextureUsages::empty());
    let depth = picture("depth", DEPTH, SAMPLES, TextureUsages::empty());
    {
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("night"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &samples,
                depth_slice: None,
                resolve_target: Some(&smooth),
                ops: Operations { load: LoadOp::Clear(default()), store: StoreOp::Discard },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..default()
        });
        // Nearest first, so what is hidden costs little.
        let shells = frame.cat.w as u32;
        if shells > 0 {
            pass.set_render_pipeline(fur);
            pass.set_bind_group(0, &gpu.only_frame, &[]);
            pass.set_vertex_buffer(0, gpu.cat_vertices.slice(..));
            pass.set_index_buffer(gpu.cat_indices.slice(..), IndexFormat::Uint16);
            pass.draw_indexed(0..gpu.cat_index_count, 0, 0..shells);
            pass.set_render_pipeline(strands);
            pass.draw(0..STRAND_VERTICES, 0..gpu.cat_vertex_count);
        }
        if options.buildings && !pieces.is_empty() {
            pass.set_render_pipeline(prop);
            pass.set_bind_group(0, &gpu.only_frame, &[]);
            pass.set_vertex_buffer(0, gpu.shapes.slice(..));
            pass.set_vertex_buffer(1, gpu.pieces.slice(..));
            for (shape, range) in gpu.shape_ranges.iter().zip(piece_ranges) {
                if !range.is_empty() {
                    pass.draw(shape.clone(), range);
                }
            }
        }
        if options.buildings && !map.buildings.is_empty() {
            pass.set_render_pipeline(building);
            pass.set_bind_group(0, &gpu.only_frame, &[]);
            pass.set_vertex_buffer(0, gpu.blocks.slice(..));
            pass.draw(0..BLOCK_VERTICES, 0..map.buildings.len() as u32);
        }
        if options.terrain {
            pass.set_render_pipeline(terrain);
            pass.set_bind_group(0, &gpu.everything, &[]);
            pass.set_index_buffer(gpu.land_indices.slice(..), IndexFormat::Uint16);
            for d in draws {
                pass.draw_indexed(d.start..d.end, 0, d.level..d.level + 1);
            }
        }
        if options.sky {
            pass.set_render_pipeline(sky);
            pass.set_bind_group(0, &gpu.only_frame, &[]);
            pass.draw(0..3, 0..1);
        }
        if !scene.powder.is_empty() {
            pass.set_render_pipeline(powder);
            pass.set_bind_group(0, &gpu.only_frame, &[]);
            pass.set_vertex_buffer(0, gpu.powder_places.slice(..));
            pass.draw(0..4, 0..scene.powder.len() as u32);
        }
    }

    queue.write_buffer(&gpu.smear, 0, bytemuck::bytes_of(&smear(&scene, &frame, size)));
    let bind_group = device.create_bind_group(
        "present",
        &cache.get_bind_group_layout(&gpu.present_layout),
        &BindGroupEntries::sequential((&smooth, &gpu.sampler, gpu.smear.as_entire_binding())),
    );
    let Some(out) = target.out_texture_color_attachment(Some(LinearRgba::BLACK)) else {
        return;
    };
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("present"),
        color_attachments: &[Some(out)],
        ..default()
    });
    pass.set_render_pipeline(present);
    pass.set_bind_group(0, &bind_group, &[]);
    pass.draw(0..3, 0..1);

    rendered.0[1].store(size.y, Ordering::Relaxed);
    rendered.0[0].store(size.x, Ordering::Relaxed);
}

/// Where the streaks of speed run from, and the cat they leave alone.
fn smear(scene: &Scene, frame: &Frame, size: UVec2) -> Smear {
    let on_picture = |relative: Vec3, w: f32| {
        let at = frame.clip_from_relative * relative.extend(w);
        (at.w > 0.01).then(|| Vec2::new(0.5 + 0.5 * at.x / at.w, 0.5 - 0.5 * at.y / at.w))
    };
    let body = scene.cat + Vec3::Y * 2.6 - scene.eye;
    let aspect = size.x as f32 / size.y as f32;
    // Share of half the picture's height that a metre covers where the cat is.
    let metre = 1.0 / (body.length().max(1.0) * (scene.fov * 0.5).tan());
    let ahead = on_picture(scene.towards, 0.0);
    Smear {
        towards: ahead.unwrap_or(Vec2::splat(0.5)),
        // Looking sideways or back, streaks from a point would be wrong.
        amount: if ahead.is_some() { scene.smear * scene.towards.dot(scene.look).max(0.0) } else { 0.0 },
        aspect,
        cat: on_picture(body, 1.0)
            .unwrap_or(Vec2::splat(0.5))
            .extend(2.4 * metre / aspect)
            .extend(1.9 * metre),
    }
}

fn frame(scene: &Scene, options: &Options, map: &Map, size: UVec2) -> Frame {
    let aspect = size.x as f32 / size.y as f32;
    let forward = scene.look.normalize_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(forward);
    let tall = (scene.fov * 0.5).tan();
    let view = Mat4::from_cols(right.extend(0.0), up.extend(0.0), (-forward).extend(0.0), Vec4::W)
        .transpose();

    // Print maps move in whole texels, or the prints in them would swim.
    let snap = |[across, texels]: [f32; 2]| {
        let texel = across / texels;
        Vec4::new(
            (scene.cat.x / texel).floor() * texel,
            (scene.cat.z / texel).floor() * texel,
            across,
            texels,
        )
    };
    let shells = options
        .shells
        .unwrap_or_else(|| {
            let [still, sprint] = scene.quality().1;
            still + (sprint - still) * scene.wind
        })
        .round()
        .clamp(0.0, 64.0);
    // From inside, the cat is the eye at the window and nothing else.
    let shells = if scene.inside { 0.0 } else { shells };
    let mut levels = [Vec4::ZERO; 16];
    for (out, level) in levels.iter_mut().zip(clipmap::levels([scene.cat.x, scene.cat.z])) {
        *out = Vec4::new(level.centre[0], level.centre[1], level.cell, 0.0);
    }
    let mut bones = [Vec4::ZERO; BONES * 3];
    for (rows, bone) in bones.chunks_exact_mut(3).zip(&scene.bones) {
        let m = Mat4::from(*bone).transpose();
        rows.copy_from_slice(&[m.x_axis, m.y_axis, m.z_axis]);
    }
    let mut solid = [Vec4::ZERO; SOLID.len() * 2];
    for (ends, bar) in solid.chunks_exact_mut(2).zip(SOLID) {
        for (end, (at, radius, bone)) in ends.iter_mut().zip(bar) {
            let place = scene.bones.get(bone).map_or(Vec3::ZERO, |b| b.transform_point3(at));
            *end = place.extend(radius);
        }
    }
    Frame {
        clip_from_relative: bevy::math::proj::perspective_infinite_reverse(scene.fov, aspect, NEAR) * view,
        camera: scene.eye.extend(scene.now as f32),
        camera_right: (right * tall * aspect).extend(0.0),
        camera_up: (up * tall).extend(0.0),
        camera_forward: forward.extend(0.0),
        moon: Vec3::new(-0.62, 0.36, -0.70).normalize().extend(0.0),
        map: Vec4::new(map.size.x as f32, map.size.y as f32, map.cell, map.step),
        focus: Vec4::new(scene.cat.x, scene.cat.z, 0.0, 0.0),
        fine: snap(FINE),
        coarse: snap(COARSE),
        cat: scene.cat.extend(shells),
        cat_right: scene.cat_axes.x_axis.extend(0.0),
        cat_up: scene.cat_axes.y_axis.extend(0.0),
        cat_back: scene.cat_axes.z_axis.extend(0.0),
        motion: Vec4::new(
            scene.wind,
            scene.sway,
            scene.bounding,
            f32::from(u8::from(options.prints)),
        ),
        mood: Vec4::from(scene.mood),
        lamp: scene.light.lamp,
        pane: scene.light.pane,
        out: scene.light.out.extend(f32::from(u8::from(scene.inside))),
        stare: scene.light.stare,
        roar: scene.light.roar,
        hour: Vec4::new(scene.light.hour, 0.0, 0.0, 0.0),
        woken: scene.light.woken,
        bones,
        solid,
        levels,
    }
}

/// The five sides of the view that are not infinitely far, in world space.
fn planes(frame: &Frame) -> [[f32; 4]; 5] {
    let m = frame.clip_from_relative.transpose();
    let [x, y, w] = [m.x_axis, m.y_axis, m.w_axis];
    [w + x, w - x, w + y, w - y, w].map(|p| {
        let d = p.w - p.truncate().dot(frame.camera.truncate());
        [p.x, p.y, p.z, d]
    })
}

/// Prints near enough to see: those for the fine map, then those for the coarse
/// one, with the number in the first group.
fn stamps(scene: &Scene, options: &Options) -> (Vec<Stamp>, u32) {
    if !options.prints {
        return (Vec::new(), 0);
    }
    let within = |across: f32, reach: f32, p: &Print| {
        let limit = across * 0.5 + reach;
        (p.x - scene.cat.x).abs() < limit && (p.z - scene.cat.z).abs() < limit
    };
    let stamp = |p: &Print| {
        let wear = wear((scene.now - p.time) as f32);
        let crater = f32::from(u8::from(p.kind == Kind::Crater));
        Stamp {
            place: Vec4::new(p.x, p.z, p.yaw, crater),
            wear: Vec4::new(wear.depth, wear.soft, (p.time * 7.3).fract() as f32, 0.0),
        }
    };
    let mut out: Vec<Stamp> =
        scene.prints.iter().filter(|p| within(FINE[0], 6.0, p)).map(stamp).collect();
    let fine = out.len() as u32;
    let far = |p: &&Print| p.kind == Kind::Crater && within(COARSE[0], 6.0, p);
    out.extend(scene.prints.iter().filter(far).map(stamp));
    (out, fine)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_matches_the_shader_layout() {
        // mat4, then 13 + motion + mood + 5 of light + 8 roars + 84 bone rows + 28 bar ends + 16 levels.
        assert_eq!(size_of::<Frame>(), 64 + (13 + 2 + 5 + 1 + 8 + 84 + 28 + 16) * 16);
    }

    /// Firefox compiles shaders with naga, which turns down some that Chrome and
    /// Safari take. One that is turned down leaves the game loading for ever.
    #[test]
    fn firefox_takes_every_shader() {
        use naga::back::{hlsl, msl, pipeline_constants::process_overrides};
        use naga::valid::{Capabilities, ValidationFlags, Validator};

        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders/");
        let common = include_str!("shaders/common.wgsl");
        let mut seen = 0;
        for file in std::fs::read_dir(folder).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            if name == "common.wgsl" {
                continue;
            }
            let own = std::fs::read_to_string(format!("{folder}{name}")).unwrap();
            let source = if name == "present.wgsl" { own } else { format!("{common}{own}") };
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
            let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
            for entry in &module.entry_points {
                let entry = (entry.stage, entry.name.as_str());
                let (module, info) = process_overrides(&module, &info, Some(entry), &Default::default()).unwrap();
                // Windows, then the Mac.
                let options = hlsl::Options { fake_missing_bindings: true, ..default() };
                hlsl::Writer::new(String::new(), &options, &default())
                    .write(&module, &info, None)
                    .unwrap_or_else(|e| panic!("{name} {entry:?} as HLSL: {e}"));
                let options = msl::Options { lang_version: (2, 4), fake_missing_bindings: true, ..default() };
                msl::write_string(&module, &info, &options, &default())
                    .unwrap_or_else(|e| panic!("{name} {entry:?} as Metal: {e}"));
            }
            seen += 1;
        }
        assert_eq!(seen, 8);
    }

    #[test]
    fn slope_mips_fill_the_whole_chain() {
        let (width, height) = (24, 16);
        let samples = (0..width * height).map(|i| (i % width * 800) as u16).collect();
        let terrain = Terrain { width, height, cell: 20.0, step: 0.025, samples, buildings: Default::default() };
        let bytes = slopes(&terrain);
        assert_eq!(bytes.len(), 4 * (24 * 16 + 12 * 8 + 6 * 4 + 3 * 2 + 1));
        // 20 m up for every 20 m east.
        let first: [f16; 2] = bytemuck::pod_read_unaligned(&bytes[..4]);
        assert_eq!(first, [f16::ONE, f16::ZERO]);
    }
}
