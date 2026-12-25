// shader.wgsl — Simple 2D sprite/character shader.

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
}

struct InstanceInput {
    @location(2) pos: vec2<f32>,
    @location(3) size: vec2<f32>,
    @location(4) uv_offset: vec2<f32>,
    @location(5) uv_size: vec2<f32>,
    @location(6) color_fg: vec4<f32>,
    @location(7) color_bg: vec4<f32>,
    @location(8) mode: u32, // 0 = ASCII, 1 = Sprite, 2 = ASCII with soft edges
    @location(9) rotation: f32, // radians, about the instance's own center
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color_fg: vec4<f32>,
    @location(2) color_bg: vec4<f32>,
    @location(3) @interpolate(flat) mode: u32,
    // Where the picture of this letter is in the texture: x, y, width, height.
    @location(4) @interpolate(flat) cell: vec4<f32>,
}

struct Globals {
    projection: mat4x4<f32>,
}

@group(1) @binding(0)
var<uniform> globals: Globals;

@vertex
fn vs_main(
    model: VertexInput,
    instance: InstanceInput,
) -> VertexOutput {
    var out: VertexOutput;

    // Rotate the quad's corners about the instance's own center, then place
    // that center at `instance.pos + half_size`. At rotation == 0.0 this
    // reduces exactly to the old `instance.pos + model.position * instance.size`.
    let half_size = instance.size * 0.5;
    let center = instance.pos + half_size;
    let local = (model.position - vec2<f32>(0.5, 0.5)) * instance.size;
    let c = cos(instance.rotation);
    let s = sin(instance.rotation);
    let rotated = vec2<f32>(local.x * c - local.y * s, local.x * s + local.y * c);
    let world_pos = center + rotated;
    out.clip_position = globals.projection * vec4<f32>(world_pos, 0.0, 1.0);
    
    out.uv = instance.uv_offset + model.uv * instance.uv_size;
    out.color_fg = instance.color_fg;
    out.color_bg = instance.color_bg;
    out.mode = instance.mode;
    out.cell = vec4<f32>(instance.uv_offset, instance.uv_size);
    
    return out;
}

@group(0) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(0) @binding(1)
var s_diffuse: sampler;

// A letter of the engine's font has this many pixels each way.
const LETTER: f32 = 8.0;

// How much of one pixel of the window a letter covers, from 0 to 1. `uv` is its middle,
// and `size` how much of the texture it spans.
fn ink(uv: vec2<f32>, size: vec2<f32>, cell: vec4<f32>) -> f32 {
    let middle = (uv - cell.xy) / cell.zw * LETTER;
    let half = size / cell.zw * LETTER * 0.5;
    let low = clamp(middle - half, vec2<f32>(0.0), vec2<f32>(LETTER));
    let high = clamp(middle + half, vec2<f32>(0.0), vec2<f32>(LETTER));
    var inked = 0.0;
    var all = 0.0;
    let first = floor(low);
    for (var y = 0; y < 5; y++) {
        for (var x = 0; x < 5; x++) {
            let at = first + vec2<f32>(f32(x), f32(y));
            let part = max(min(at + 1.0, high) - max(at, low), vec2<f32>(0.0));
            let area = part.x * part.y;
            if (area > 0.0) {
                let there = cell.xy + (at + 0.5) / LETTER * cell.zw;
                all += area;
                inked += area * step(0.5, textureSampleLevel(t_diffuse, s_diffuse, there, 0.0).r);
            }
        }
    }
    return inked / max(all, 0.000001);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel = fwidth(in.uv);
    if (in.mode == 2u) {
        let covered = ink(in.uv, pixel, in.cell);
        if (in.color_bg.a < 0.01) {
            return vec4<f32>(in.color_fg.rgb, in.color_fg.a * covered);
        }
        return mix(in.color_bg, in.color_fg, covered);
    }
    if (in.mode == 0u) {
        // ASCII Mode: Use red channel as font mask
        let font_sample = textureSample(t_diffuse, s_diffuse, in.uv).r;
        
        if (font_sample > 0.5) {
            return in.color_fg;
        } else {
            if (in.color_bg.a < 0.01) {
                discard;
            }
            return in.color_bg;
        }
    } else {
        // Sprite Mode: Standard texture sampling
        let tex_sample = textureSample(t_diffuse, s_diffuse, in.uv);
        
        // Multiply by fg color for tinting (standard 2D practice)
        let final_color = tex_sample * in.color_fg;
        
        if (final_color.a < 0.01) {
            discard;
        }
        return final_color;
    }
}

// Along one direction: two places to look at the picture, and how much each counts, so
// that together they are the average of `low` to `high`, in pixels of the picture. The
// card gives the average of two pixels when it is asked for a place between them.
struct Looks {
    place: vec2<f32>,
    weight: vec2<f32>,
}

fn looks(low: f32, high: f32, first: f32) -> Looks {
    let a = max(min(first + 1.0, high) - max(first, low), 0.0);
    let b = max(min(first + 2.0, high) - max(first + 1.0, low), 0.0);
    let c = max(min(first + 3.0, high) - max(first + 2.0, low), 0.0);
    let d = max(min(first + 4.0, high) - max(first + 3.0, low), 0.0);
    var out: Looks;
    out.weight = vec2<f32>(a + b, c + d);
    out.place = vec2<f32>(
        first + 0.5 + b / max(a + b, 0.000001),
        first + 2.5 + d / max(c + d, 0.000001),
    );
    return out;
}

// The world of a game, made smaller. Each pixel of the window gets the average of
// exactly what it covers: up to three pixels each way, and more in a window that is
// smaller than the view.
@fragment
fn fs_shrink(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(t_diffuse));
    let half = fwidth(in.uv) * size * 0.5;
    let low = max(in.uv * size - half, vec2<f32>(0.0));
    let high = min(in.uv * size + half, size);
    let first = floor(low);
    var sum = vec3<f32>(0.0);
    var all = 0.0;
    for (var y = 0.0; first.y + y < high.y && y < 16.0; y += 4.0) {
        let down = looks(low.y, high.y, first.y + y);
        for (var x = 0.0; first.x + x < high.x && x < 16.0; x += 4.0) {
            let across = looks(low.x, high.x, first.x + x);
            for (var n = 0; n < 4; n++) {
                let weight = across.weight[n & 1] * down.weight[n >> 1u];
                if (weight > 0.0) {
                    let at = vec2<f32>(across.place[n & 1], down.place[n >> 1u]) / size;
                    sum += textureSampleLevel(t_diffuse, s_diffuse, at, 0.0).rgb * weight;
                    all += weight;
                }
            }
        }
    }
    return vec4<f32>(sum / max(all, 0.000001), 1.0);
}
