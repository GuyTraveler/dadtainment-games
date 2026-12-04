// The cloud pass's occluders: the islands' far meshes drawn into a small
// view of their own, writing how far each pixel is from the camera (m).
// The clouds stop marching there, so islands stand inside the clouds.

fn dad_fragment(f: DadFragment) -> vec4<f32> {
    return vec4<f32>(length(f.world_position - dad_camera_position()), 0.0, 0.0, 1.0);
}
