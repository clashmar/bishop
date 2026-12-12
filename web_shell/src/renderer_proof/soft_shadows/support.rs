use bishop::material::LightPassGeometry;

pub(super) fn light_geometry_cases() -> [(&'static str, LightPassGeometry); 4] {
    [
        (
            "point",
            LightPassGeometry::Point {
                center: [16.0, 16.0],
                radius: 100.0,
                attenuation: 1.0,
            },
        ),
        (
            "spot",
            LightPassGeometry::Spot {
                origin: [16.0, 16.0],
                direction: [1.0, 0.0],
                range: 100.0,
                attenuation: 1.0,
                inner_angle_radians: 0.2,
                outer_angle_radians: 1.2,
            },
        ),
        (
            "directional",
            LightPassGeometry::Directional {
                direction: [1.0, 0.0],
            },
        ),
        (
            "area",
            LightPassGeometry::Area {
                center: [16.0, 16.0],
                width: 16.0,
                height: 12.0,
                rotation_radians: 0.0,
                range: 100.0,
                attenuation: 1.0,
            },
        ),
    ]
}
