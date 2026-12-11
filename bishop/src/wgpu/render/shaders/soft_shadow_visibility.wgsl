const SOFT_SHADOW_DISK: array<vec2<f32>, 48> = array<vec2<f32>, 48>(
    vec2<f32>(0.10206207, 0.00000000),
    vec2<f32>(-0.13034963, 0.11941094),
    vec2<f32>(0.01995210, -0.22734390),
    vec2<f32>(0.16429727, 0.21429670),
    vec2<f32>(-0.30150570, -0.05333211),
    vec2<f32>(0.28561252, -0.18168330),
    vec2<f32>(-0.09553180, 0.35537353),
    vec2<f32>(-0.18218950, -0.35079479),
    vec2<f32>(0.39527834, 0.14435501),
    vec2<f32>(-0.41122124, 0.16974615),
    vec2<f32>(0.19823581, -0.42361842),
    vec2<f32>(0.14649122, 0.46703710),
    vec2<f32>(-0.44152625, -0.25587348),
    vec2<f32>(0.51796055, -0.11387217),
    vec2<f32>(-0.31610326, 0.44962436),
    vec2<f32>(-0.07302717, -0.56354565),
    vec2<f32>(0.44831521, 0.37784054),
    vec2<f32>(-0.60329175, 0.02494801),
    vec2<f32>(0.44005502, -0.43791352),
    vec2<f32>(-0.02944139, 0.63669711),
    vec2<f32>(-0.41871376, -0.50175903),
    vec2<f32>(0.66328883, 0.08924457),
    vec2<f32>(-0.56200328, 0.39102725),
    vec2<f32>(0.15357162, -0.68264126),
    vec2<f32>(0.35520317, 0.61987690),
    vec2<f32>(-0.69438822, -0.22152878),
    vec2<f32>(0.67450979, -0.31164063),
    vec2<f32>(-0.29221449, 0.69823159),
    vec2<f32>(-0.26079500, -0.72507653),
    vec2<f32>(0.69394749, 0.36471935),
    vec2<f32>(-0.77080106, 0.20318069),
    vec2<f32>(0.43812864, -0.68139070),
    vec2<f32>(0.13937131, 0.81096176),
    vec2<f32>(-0.66049772, -0.51152656),
    vec2<f32>(0.84489661, -0.06999796),
    vec2<f32>(-0.58400166, 0.63128868),
    vec2<f32>(0.00425395, -0.87200835),
    vec2<f32>(0.59386820, 0.65465301),
    vec2<f32>(-0.89176930, -0.08264898),
    vec2<f32>(0.72259694, -0.54842532),
    vec2<f32>(-0.16440692, 0.90372582),
    vec2<f32>(-0.49523252, -0.78697401),
    vec2<f32>(0.90750240, 0.24870878),
    vec2<f32>(-0.84695613, 0.43464390),
    vec2<f32>(0.33470343, -0.90280504),
    vec2<f32>(0.36709254, 0.90175370),
    vec2<f32>(-0.88942417, -0.42151471),
    vec2<f32>(0.95062258, -0.29308710)
);

fn filtered_visibility(
    visibility_mask: texture_2d<f32>,
    visibility_sampler: sampler,
    uv: vec2<f32>,
    has_visibility_mask: bool,
    shadow_softness: f32,
    shadow_strength: f32,
    target_resolution: vec2<f32>,
) -> f32 {
    if !has_visibility_mask {
        return 1.0;
    }
    let center = textureSampleLevel(visibility_mask, visibility_sampler, uv, 0.0);
    let center_visibility = center.a;
    if center.r >= 0.5 {
        return center_visibility;
    }
    if center_visibility >= 1.0 {
        return 1.0;
    }
    var filtered = center_visibility;
    if shadow_softness > 0.0 {
        let resolution = max(target_resolution, vec2<f32>(1.0));
        let radius = min(shadow_softness, length(resolution));
        var visibility_sum = center_visibility;
        var visibility_sample_count = 1.0;
        for (var i = 0u; i < 48u; i += 1u) {
            let sample_uv = clamp(uv + SOFT_SHADOW_DISK[i] * radius / resolution, vec2<f32>(0.0), vec2<f32>(1.0));
            let sample = textureSampleLevel(visibility_mask, visibility_sampler, sample_uv, 0.0);
            if sample.r < 0.5 {
                visibility_sum += sample.a;
                visibility_sample_count += 1.0;
            }
        }
        filtered = visibility_sum / visibility_sample_count;
    }
    return mix(1.0, filtered, shadow_strength);
}
