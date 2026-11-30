const SOFT_SHADOW_DISK: array<vec2<f32>, 24> = array<vec2<f32>, 24>(
    vec2<f32>(0.14433757, 0.0), vec2<f32>(-0.18434222, 0.16887257),
    vec2<f32>(0.02821653, -0.32151282), vec2<f32>(0.23235143, 0.30306129),
    vec2<f32>(-0.42639345, -0.075423), vec2<f32>(0.4039171, -0.25693899),
    vec2<f32>(-0.13510236, 0.50257406), vec2<f32>(-0.25765486, -0.49609875),
    vec2<f32>(0.55900798, 0.20414882), vec2<f32>(-0.58155466, 0.24005731),
    vec2<f32>(0.28034777, -0.59908691), vec2<f32>(0.20716987, 0.6604902),
    vec2<f32>(-0.62441241, -0.36185975), vec2<f32>(0.73250683, -0.16103957),
    vec2<f32>(-0.44703752, 0.63586486), vec2<f32>(-0.10327602, -0.7969739),
    vec2<f32>(0.63401345, 0.53434721), vec2<f32>(-0.85318337, 0.03528181),
    vec2<f32>(0.62233177, -0.61930324), vec2<f32>(-0.04163641, 0.90042568),
    vec2<f32>(-0.59215068, -0.70959442), vec2<f32>(0.93803206, 0.12621089),
    vec2<f32>(-0.79479267, 0.55299604), vec2<f32>(0.21718307, -0.96540053),
);

fn filtered_visibility(
    visibility_mask: texture_2d<f32>,
    visibility_sampler: sampler,
    uv: vec2<f32>,
    has_visibility_mask: bool,
    shadow_softness: f32,
    target_resolution: vec2<f32>,
) -> f32 {
    if !has_visibility_mask {
        return 1.0;
    }
    let center = textureSampleLevel(visibility_mask, visibility_sampler, uv, 0.0);
    let center_visibility = center.a;
    if shadow_softness <= 0.0 || center.r >= 0.5 {
        return center_visibility;
    }
    let resolution = max(target_resolution, vec2<f32>(1.0));
    let radius = min(shadow_softness, length(resolution));
    var visibility_sum = center_visibility;
    var visibility_sample_count = 1.0;
    for (var i = 0u; i < 24u; i += 1u) {
        let sample_uv = clamp(uv + SOFT_SHADOW_DISK[i] * radius / resolution, vec2<f32>(0.0), vec2<f32>(1.0));
        let sample = textureSampleLevel(visibility_mask, visibility_sampler, sample_uv, 0.0);
        if sample.r < 0.5 {
            visibility_sum += sample.a;
            visibility_sample_count += 1.0;
        }
    }
    return visibility_sum / visibility_sample_count;
}
