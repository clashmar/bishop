const vec2 SOFT_SHADOW_DISK[24] = vec2[24](
    vec2(0.14433757, 0.0), vec2(-0.18434222, 0.16887257),
    vec2(0.02821653, -0.32151282), vec2(0.23235143, 0.30306129),
    vec2(-0.42639345, -0.075423), vec2(0.4039171, -0.25693899),
    vec2(-0.13510236, 0.50257406), vec2(-0.25765486, -0.49609875),
    vec2(0.55900798, 0.20414882), vec2(-0.58155466, 0.24005731),
    vec2(0.28034777, -0.59908691), vec2(0.20716987, 0.6604902),
    vec2(-0.62441241, -0.36185975), vec2(0.73250683, -0.16103957),
    vec2(-0.44703752, 0.63586486), vec2(-0.10327602, -0.7969739),
    vec2(0.63401345, 0.53434721), vec2(-0.85318337, 0.03528181),
    vec2(0.62233177, -0.61930324), vec2(-0.04163641, 0.90042568),
    vec2(-0.59215068, -0.70959442), vec2(0.93803206, 0.12621089),
    vec2(-0.79479267, 0.55299604), vec2(0.21718307, -0.96540053)
);

float filtered_visibility(
    sampler2D visibility_mask,
    vec2 uv,
    bool has_visibility_mask,
    float shadow_softness,
    vec2 target_resolution
) {
    if (!has_visibility_mask) return 1.0;
    vec4 center = texture(visibility_mask, uv);
    float center_visibility = center.a;
    if (shadow_softness <= 0.0 || center.r >= 0.5) return center_visibility;
    vec2 resolution = max(target_resolution, vec2(1.0));
    float radius = min(shadow_softness, length(resolution));
    float visibility_sum = center_visibility;
    float visibility_sample_count = 1.0;
    for (int i = 0; i < 24; i++) {
        vec2 sample_uv = clamp(uv + SOFT_SHADOW_DISK[i] * radius / resolution, vec2(0.0), vec2(1.0));
        vec4 visibility_sample = texture(visibility_mask, sample_uv);
        if (visibility_sample.r < 0.5) {
            visibility_sum += visibility_sample.a;
            visibility_sample_count += 1.0;
        }
    }
    return visibility_sum / visibility_sample_count;
}
